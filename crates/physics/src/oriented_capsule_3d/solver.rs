//! Bounded oriented-capsule rigid-body solver: sequential impulses with 3D
//! angular terms, two-direction Coulomb friction, restitution, positional
//! correction, support-graph sleeping and conservative CCD.
use super::body::OrientedCapsuleBody3D;
use super::contacts::{
    ContactManifold3D, Shape, capsule_capsule_contact_with_tolerance,
    capsule_obb_contact_with_tolerance, capsule_shape_proximity,
    capsule_sphere_contact_with_tolerance,
};
use super::primitive::{
    OrientedBox3D, OrientedCapsule3, OrientedCapsule3dError, StaticOrientedBox3D,
    StaticOrientedCapsule3D, capsule_inertia_3d,
};
use super::sweep::{SweepShape, SweptBound, candidate_sweep_axes, swept_pair_bound};
use super::{
    CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR, MAX_BODIES_3D, MAX_CONTACTS_3D, MAX_IMPACTS_3D,
    RESTITUTION_VELOCITY_THRESHOLD, SLEEP_LINEAR_VELOCITY_3D, add3, cross3, dot3, finite3,
    integrate_quaternion, is_unit_quaternion, neg3, norm3, normalize_quaternion, normalize3,
    quaternion_axis, quaternion_from_y_axis, scale3, sub3,
};
use crate::rigid_3d::StaticBox3D;
use crate::sphere_3d::StaticSphere3D;

const WORLD: usize = 0;

#[derive(Clone, Copy, Debug)]
struct Motion3 {
    center: [f64; 3],
    velocity: [f64; 3],
    axis: [f64; 3],
    orientation: [f64; 4],
    angular_velocity: [f64; 3],
    inv_mass: f64,
    inv_inertia_axial: f64,
    inv_inertia_perpendicular: f64,
    sleep_radius: f64,
    sleeping: bool,
}

impl Default for Motion3 {
    fn default() -> Self {
        Self {
            center: [0.0; 3],
            velocity: [0.0; 3],
            axis: [0.0, 1.0, 0.0],
            orientation: [0.0, 0.0, 0.0, 1.0],
            angular_velocity: [0.0; 3],
            inv_mass: 0.0,
            inv_inertia_axial: 0.0,
            inv_inertia_perpendicular: 0.0,
            sleep_radius: 0.0,
            sleeping: false,
        }
    }
}

impl Motion3 {
    fn inverse_inertia_apply(&self, vector: [f64; 3]) -> [f64; 3] {
        let parallel = dot3(self.axis, vector);
        add3(
            scale3(vector, self.inv_inertia_perpendicular),
            scale3(
                self.axis,
                (self.inv_inertia_axial - self.inv_inertia_perpendicular) * parallel,
            ),
        )
    }

    fn point_velocity(&self, arm: [f64; 3]) -> [f64; 3] {
        add3(self.velocity, cross3(self.angular_velocity, arm))
    }

    fn sleep_speed(&self) -> f64 {
        norm3(self.velocity).max(self.sleep_radius * norm3(self.angular_velocity))
    }

    fn finite(&self) -> bool {
        finite3(self.center)
            && finite3(self.velocity)
            && finite3(self.axis)
            && finite3(self.angular_velocity)
            && is_unit_quaternion(self.orientation)
            && self.inv_mass.is_finite()
            && self.inv_inertia_axial.is_finite()
            && self.inv_inertia_perpendicular.is_finite()
    }
}

#[derive(Clone, Copy, Debug)]
struct Part {
    /// Index into `World3::motions`; `0` is the fixed world.
    owner: usize,
    /// Fixed geometry for static parts; `None` for dynamic capsules.
    fixed: Option<Shape>,
    half_segment: f64,
    radius: f64,
    restitution: f64,
    friction: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct PointState {
    r_a: [f64; 3],
    r_b: [f64; 3],
    c_an: [f64; 3],
    c_bn: [f64; 3],
    c_at: [[f64; 3]; 2],
    c_bt: [[f64; 3]; 2],
    k_n: f64,
    k_t: [f64; 2],
    target_vn: f64,
    jn: f64,
    jt: [f64; 2],
}

#[derive(Clone, Copy, Debug)]
struct Constraint {
    a: usize,
    b: usize,
    normal: [f64; 3],
    tangent: [[f64; 3]; 2],
    friction: f64,
    points: [PointState; 2],
    count: usize,
    k_off: f64,
}

/// True when non-negative normal forces at the loaded contact points can sum to
/// zero torque: either no loaded contact exerts torque, the torque vectors sum
/// to zero, or they are collinear with both positive and negative directions
/// (so two-point loads on opposite sides of the centre can balance).
fn wrench_balanced(torques: &[[f64; 3]], tolerance: f64) -> bool {
    let mut nonzero: Vec<[f64; 3]> = Vec::with_capacity(torques.len());
    for &torque in torques {
        if norm3(torque) > tolerance {
            nonzero.push(torque);
        }
    }
    if nonzero.is_empty() {
        return true;
    }
    let mut sum = [0.0; 3];
    for torque in &nonzero {
        sum = add3(sum, *torque);
    }
    if norm3(sum) <= tolerance {
        return true;
    }
    let direction = normalize3(nonzero[0]).unwrap_or([0.0, 1.0, 0.0]);
    let mut positive = false;
    let mut negative = false;
    for torque in &nonzero {
        let magnitude = norm3(*torque);
        let along = dot3(*torque, direction);
        let perpendicular = sub3(*torque, scale3(direction, along));
        if norm3(perpendicular) > 1e-6 * magnitude.max(tolerance) {
            return false;
        }
        if along > 0.0 {
            positive = true;
        } else {
            negative = true;
        }
    }
    positive && negative
}

/// Deterministic tangent frame for a unit normal, derived from a geometric
/// reference vector so the frame (and anisotropic friction effective masses)
/// rotate with the scene. Falls back to the world axes only when the reference
/// is parallel to the normal.
fn tangent_frame(normal: [f64; 3], reference: [f64; 3]) -> [[f64; 3]; 2] {
    let mut reference = reference;
    if norm3(cross3(normal, reference)) <= 1e-9 * norm3(reference).max(1e-12) {
        reference = if normal[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
    }
    let tangent_1 = normalize3(cross3(normal, reference)).unwrap_or([1.0, 0.0, 0.0]);
    let tangent_2 = cross3(normal, tangent_1);
    [tangent_1, tangent_2]
}

/// Picks a geometric reference direction for the contact tangent frame:
/// the capsule axis, otherwise the target's own axis/direction; world axes are
/// only a last resort for fully coaxial symmetric configurations.
fn contact_tangent_reference(
    capsule: OrientedCapsule3,
    target: Shape,
    normal: [f64; 3],
) -> [f64; 3] {
    let parallel = |candidate: [f64; 3]| -> bool {
        let length = norm3(candidate);
        length <= 1e-12 || norm3(cross3(normal, candidate)) <= 1e-9 * length
    };
    let mut candidates: Vec<[f64; 3]> = vec![capsule.axis];
    match target {
        Shape::Capsule(other) => candidates.push(other.axis),
        Shape::Box(obb) => candidates.extend(obb.axes()),
        Shape::Sphere { center, .. } => candidates.push(sub3(center, capsule.center)),
    }
    for candidate in candidates {
        if !parallel(candidate) {
            return candidate;
        }
    }
    capsule.axis
}

fn static_box_valid(fixed: &StaticBox3D) -> bool {
    finite3(fixed.center)
        && fixed
            .half_extents
            .iter()
            .all(|value| value.is_finite() && *value > 0.0)
        && fixed.restitution.is_finite()
        && (0.0..=1.0).contains(&fixed.restitution)
        && fixed.friction.is_finite()
        && fixed.friction >= 0.0
}

fn static_sphere_valid(fixed: &StaticSphere3D) -> bool {
    finite3(fixed.center)
        && fixed.radius.is_finite()
        && fixed.radius > 0.0
        && fixed.restitution.is_finite()
        && (0.0..=1.0).contains(&fixed.restitution)
        && fixed.friction.is_finite()
        && fixed.friction >= 0.0
}

fn contact_between(
    capsule: OrientedCapsule3,
    target: Shape,
    tolerance: f64,
) -> Option<ContactManifold3D> {
    match target {
        Shape::Capsule(other) => capsule_capsule_contact_with_tolerance(capsule, other, tolerance),
        Shape::Sphere { center, radius } => {
            capsule_sphere_contact_with_tolerance(capsule, center, radius, tolerance)
        }
        Shape::Box(obb) => capsule_obb_contact_with_tolerance(capsule, obb, tolerance),
    }
}

struct World3 {
    motions: Vec<Motion3>,
    parts: Vec<Part>,
    tolerance_margin: f64,
}

impl World3 {
    fn build(
        bodies: &[OrientedCapsuleBody3D],
        boxes: &[StaticBox3D],
        oriented_boxes: &[StaticOrientedBox3D],
        capsules: &[StaticOrientedCapsule3D],
        spheres: &[StaticSphere3D],
    ) -> Result<Self, OrientedCapsule3dError> {
        let mut motions = Vec::with_capacity(bodies.len() + 1);
        motions.push(Motion3::default());
        let mut parts = Vec::with_capacity(
            bodies.len() + boxes.len() + oriented_boxes.len() + capsules.len() + spheres.len(),
        );
        let mut extent = 1.0_f64;
        for body in bodies {
            let inv_mass = body.mass.recip();
            let inertia = capsule_inertia_3d(body.mass, body.half_segment, body.radius);
            let inv_inertia_axial = inertia.axial.recip();
            let inv_inertia_perpendicular = inertia.perpendicular.recip();
            if !inv_mass.is_finite()
                || inv_mass <= 0.0
                || !inv_inertia_axial.is_finite()
                || inv_inertia_axial <= 0.0
                || !inv_inertia_perpendicular.is_finite()
                || inv_inertia_perpendicular <= 0.0
            {
                return Err(OrientedCapsule3dError::InvalidBody);
            }
            let owner = motions.len();
            motions.push(Motion3 {
                center: body.center,
                velocity: body.velocity,
                axis: body.axis,
                orientation: body.orientation,
                angular_velocity: body.angular_velocity,
                inv_mass,
                inv_inertia_axial,
                inv_inertia_perpendicular,
                sleep_radius: body.half_segment + body.radius,
                sleeping: body.sleeping,
            });
            parts.push(Part {
                owner,
                fixed: None,
                half_segment: body.half_segment,
                radius: body.radius,
                restitution: body.restitution,
                friction: body.friction,
            });
            extent = extent.max(body.half_segment + body.radius);
        }
        let mut push_fixed = |shape: Shape, restitution: f64, friction: f64| {
            extent = extent.max(shape.extent());
            parts.push(Part {
                owner: WORLD,
                fixed: Some(shape),
                half_segment: 0.0,
                radius: 0.0,
                restitution,
                friction,
            });
        };
        for fixed in boxes {
            push_fixed(
                Shape::Box(OrientedBox3D {
                    center: fixed.center,
                    half_extents: fixed.half_extents,
                    orientation: [0.0, 0.0, 0.0, 1.0],
                }),
                fixed.restitution,
                fixed.friction,
            );
        }
        for fixed in oriented_boxes {
            push_fixed(Shape::Box(fixed.shape()), fixed.restitution, fixed.friction);
        }
        for fixed in capsules {
            push_fixed(
                Shape::Capsule(fixed.shape()),
                fixed.restitution,
                fixed.friction,
            );
        }
        for fixed in spheres {
            push_fixed(
                Shape::Sphere {
                    center: fixed.center,
                    radius: fixed.radius,
                },
                fixed.restitution,
                fixed.friction,
            );
        }
        Ok(Self {
            motions,
            parts,
            tolerance_margin: (CONTACT_TOLERANCE_FACTOR + CONTACT_SKIN_FACTOR) * extent,
        })
    }

    fn shape_at(&self, index: usize) -> Shape {
        let part = self.parts[index];
        if let Some(shape) = part.fixed {
            return shape;
        }
        let motion = self.motions[part.owner];
        Shape::Capsule(OrientedCapsule3 {
            center: motion.center,
            axis: motion.axis,
            half_segment: part.half_segment,
            radius: part.radius,
        })
    }

    /// `(center, velocity, angular_velocity)` for a part.
    fn part_kinematics(&self, index: usize) -> ([f64; 3], [f64; 3], [f64; 3]) {
        let part = self.parts[index];
        if let Some(shape) = part.fixed {
            return (shape.center(), [0.0; 3], [0.0; 3]);
        }
        let motion = self.motions[part.owner];
        (motion.center, motion.velocity, motion.angular_velocity)
    }

    fn part_sweep_shape(&self, index: usize) -> Option<SweepShape> {
        let (_, velocity, angular_velocity) = self.part_kinematics(index);
        SweepShape::from_shape(self.shape_at(index), velocity, angular_velocity)
    }

    fn pair_tolerance(&self, shape_a: Shape, shape_b: Shape) -> f64 {
        let base = CONTACT_TOLERANCE_FACTOR * shape_a.extent().max(shape_b.extent()).max(1.0);
        let skin = CONTACT_SKIN_FACTOR * shape_a.min_feature().min(shape_b.min_feature()).max(0.0);
        base.max(skin)
    }

    /// Sweep target gap: contact is only generated at `gap <= pair_tolerance`,
    /// so the conservative sweep aims slightly inside that band in case its
    /// root lands on the band boundary with rounding error.
    fn sweep_target(&self, shape_a: Shape, shape_b: Shape) -> f64 {
        let base = CONTACT_TOLERANCE_FACTOR * shape_a.extent().max(shape_b.extent()).max(1.0);
        (self.pair_tolerance(shape_a, shape_b) - 2.0 * base).max(0.0)
    }

    /// Near-contact band: pairs inside this gap are handled as contact-limited
    /// substeps instead of swept. Rotating shapes can otherwise make the
    /// conservative support bound report an asymptotically small impact time
    /// while the real gap stays just above the contact band (grazing spin);
    /// limiting the step to `min_feature / closing_speed` keeps any approach
    /// within one feature size, so the contact is always generated and cannot
    /// tunnel.
    fn sweep_band(&self, shape_a: Shape, shape_b: Shape) -> f64 {
        let skin = CONTACT_SKIN_FACTOR * shape_a.min_feature().min(shape_b.min_feature()).max(0.0);
        self.pair_tolerance(shape_a, shape_b) + skin
    }

    fn broadphase(&self, sweep_time: f64, margin: f64) -> Vec<(usize, usize)> {
        let count = self.parts.len();
        if count < 2 {
            return Vec::new();
        }
        let mut min_x = vec![0.0_f64; count];
        let mut max_x = vec![0.0_f64; count];
        let mut min_y = vec![0.0_f64; count];
        let mut max_y = vec![0.0_f64; count];
        let mut min_z = vec![0.0_f64; count];
        let mut max_z = vec![0.0_f64; count];
        for index in 0..count {
            let shape = self.shape_at(index);
            let (center, half) = shape.aabb();
            let (_, velocity, angular_velocity) = self.part_kinematics(index);
            let rotation = if sweep_time > 0.0 {
                shape.bounding_radius() * norm3(angular_velocity) * sweep_time
            } else {
                0.0
            };
            let sweep_x = velocity[0].abs() * sweep_time + rotation;
            let sweep_y = velocity[1].abs() * sweep_time + rotation;
            let sweep_z = velocity[2].abs() * sweep_time + rotation;
            min_x[index] = center[0] - half[0] - sweep_x - margin;
            max_x[index] = center[0] + half[0] + sweep_x + margin;
            min_y[index] = center[1] - half[1] - sweep_y - margin;
            max_y[index] = center[1] + half[1] + sweep_y + margin;
            min_z[index] = center[2] - half[2] - sweep_z - margin;
            max_z[index] = center[2] + half[2] + sweep_z + margin;
        }
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by(|&a, &b| min_x[a].total_cmp(&min_x[b]).then(a.cmp(&b)));
        let mut active: Vec<usize> = Vec::new();
        let mut pairs = Vec::new();
        for &index in &order {
            active.retain(|&other| max_x[other] >= min_x[index]);
            for &other in &active {
                if self.parts[other].owner == WORLD && self.parts[index].owner == WORLD {
                    continue;
                }
                if min_y[other] > max_y[index]
                    || min_y[index] > max_y[other]
                    || min_z[other] > max_z[index]
                    || min_z[index] > max_z[other]
                {
                    continue;
                }
                let pair = if other < index {
                    (other, index)
                } else {
                    (index, other)
                };
                pairs.push(pair);
            }
            active.push(index);
        }
        pairs.sort_unstable();
        pairs
    }

    fn contact_pairs(&self) -> Vec<(usize, usize)> {
        self.broadphase(0.0, self.tolerance_margin)
    }

    fn prepare(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), OrientedCapsule3dError> {
        if !finite3(gravity)
            || !dt.is_finite()
            || dt <= 0.0
            || dt > 1.0
            || !(1..=64).contains(&iterations)
        {
            return Err(OrientedCapsule3dError::InvalidConfig);
        }
        for motion in &mut self.motions[1..] {
            let axis = normalize3(motion.axis).ok_or(OrientedCapsule3dError::InvalidBody)?;
            if (norm3(axis) - 1.0).abs() > super::AXIS_UNIT_TOLERANCE {
                return Err(OrientedCapsule3dError::InvalidBody);
            }
            motion.axis = axis;
            let orientation = normalize_quaternion(motion.orientation)
                .ok_or(OrientedCapsule3dError::InvalidBody)?;
            let derived_axis = quaternion_axis(orientation);
            // The stored `axis` is authoritative for geometry; resynchronise a
            // stale orientation after direct axis mutation.
            if norm3(sub3(derived_axis, axis)) > 1e-6 {
                motion.orientation = quaternion_from_y_axis(axis);
            } else {
                motion.orientation = orientation;
            }
            let speed = motion.sleep_speed();
            if motion.sleeping && speed <= SLEEP_LINEAR_VELOCITY_3D {
                motion.velocity = [0.0; 3];
                motion.angular_velocity = [0.0; 3];
            } else {
                motion.velocity = add3(motion.velocity, scale3(gravity, dt));
            }
            if !motion.finite() {
                return Err(OrientedCapsule3dError::InvalidBody);
            }
        }
        Ok(())
    }

    fn advance(&mut self, time: f64) -> Result<(), OrientedCapsule3dError> {
        for motion in &mut self.motions[1..] {
            motion.center = add3(motion.center, scale3(motion.velocity, time));
            if time != 0.0 && norm3(motion.angular_velocity) != 0.0 {
                let orientation =
                    integrate_quaternion(motion.orientation, motion.angular_velocity, time)
                        .ok_or(OrientedCapsule3dError::InvalidBody)?;
                motion.orientation = orientation;
                motion.axis = quaternion_axis(orientation);
            }
            if !motion.finite() {
                return Err(OrientedCapsule3dError::InvalidBody);
            }
        }
        Ok(())
    }

    fn project_positions(&mut self, iterations: usize) -> Result<(), OrientedCapsule3dError> {
        for _ in 0..iterations {
            let pairs = self.contact_pairs();
            let mut corrected = false;
            for (a, b) in pairs {
                let shape_a = self.shape_at(a);
                let shape_b = self.shape_at(b);
                let Some(capsule) = shape_a.as_capsule() else {
                    continue;
                };
                let proximity = capsule_shape_proximity(capsule, shape_b);
                if proximity.gap >= 0.0 {
                    continue;
                }
                let penetration = -proximity.gap;
                let owner_a = self.parts[a].owner;
                let owner_b = self.parts[b].owner;
                let inv_a = self.motions[owner_a].inv_mass;
                let inv_b = self.motions[owner_b].inv_mass;
                let total = inv_a + inv_b;
                if total <= 0.0 || !total.is_finite() {
                    continue;
                }
                let scale = penetration / total;
                let normal = proximity.normal;
                if inv_a > 0.0 {
                    let motion = &mut self.motions[owner_a];
                    motion.center = sub3(motion.center, scale3(normal, scale * inv_a));
                    corrected = true;
                }
                if inv_b > 0.0 {
                    let motion = &mut self.motions[owner_b];
                    motion.center = add3(motion.center, scale3(normal, scale * inv_b));
                    corrected = true;
                }
            }
            if !corrected {
                break;
            }
        }
        if self.motions[1..].iter().any(|motion| !motion.finite()) {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        Ok(())
    }

    #[allow(clippy::too_many_lines)]
    fn collect_contacts(&self) -> Result<Vec<Constraint>, OrientedCapsule3dError> {
        let mut constraints = Vec::new();
        for (a, b) in self.contact_pairs() {
            let shape_a = self.shape_at(a);
            let shape_b = self.shape_at(b);
            let Some(capsule) = shape_a.as_capsule() else {
                continue;
            };
            let tolerance = self.pair_tolerance(shape_a, shape_b);
            let Some(manifold) = contact_between(capsule, shape_b, tolerance) else {
                continue;
            };
            let owner_a = self.parts[a].owner;
            let owner_b = self.parts[b].owner;
            let restitution = self.parts[a].restitution.max(self.parts[b].restitution);
            let friction = if owner_b == WORLD {
                self.parts[b].friction
            } else if owner_a == WORLD {
                self.parts[a].friction
            } else {
                self.parts[a].friction.max(self.parts[b].friction)
            };
            if constraints.len() >= MAX_CONTACTS_3D {
                return Err(OrientedCapsule3dError::Capacity);
            }
            let motion_a = self.motions[owner_a];
            let motion_b = self.motions[owner_b];
            let normal = manifold.normal;
            let tangent_reference = contact_tangent_reference(capsule, shape_b, normal);
            let tangent = tangent_frame(normal, tangent_reference);
            let mut points = [PointState::default(); 2];
            let mut count = 0usize;
            for index in 0..manifold.count {
                let contact = manifold.points[index];
                if !finite3(contact.position) || !contact.penetration.is_finite() {
                    return Err(OrientedCapsule3dError::InvalidBody);
                }
                let arm_a = sub3(contact.position, motion_a.center);
                let arm_b = if owner_b == WORLD {
                    [0.0; 3]
                } else {
                    sub3(contact.position, motion_b.center)
                };
                let c_an = cross3(arm_a, normal);
                let c_bn = cross3(arm_b, normal);
                let k_n = motion_a.inv_mass
                    + motion_b.inv_mass
                    + dot3(c_an, motion_a.inverse_inertia_apply(c_an))
                    + dot3(c_bn, motion_b.inverse_inertia_apply(c_bn));
                let mut k_t = [0.0; 2];
                let mut c_at = [[0.0; 3]; 2];
                let mut c_bt = [[0.0; 3]; 2];
                for (tangent_index, direction) in tangent.iter().enumerate() {
                    let c_a = cross3(arm_a, *direction);
                    let c_b = cross3(arm_b, *direction);
                    c_at[tangent_index] = c_a;
                    c_bt[tangent_index] = c_b;
                    k_t[tangent_index] = motion_a.inv_mass
                        + motion_b.inv_mass
                        + dot3(c_a, motion_a.inverse_inertia_apply(c_a))
                        + dot3(c_b, motion_b.inverse_inertia_apply(c_b));
                }
                if !k_n.is_finite()
                    || k_n <= 0.0
                    || k_t.iter().any(|value| !value.is_finite() || *value <= 0.0)
                {
                    return Err(OrientedCapsule3dError::InvalidBody);
                }
                let velocity_a = motion_a.point_velocity(arm_a);
                let velocity_b = motion_b.point_velocity(arm_b);
                let relative = sub3(velocity_a, velocity_b);
                let normal_speed = dot3(relative, normal);
                let target_vn = if normal_speed > RESTITUTION_VELOCITY_THRESHOLD {
                    -restitution * normal_speed
                } else {
                    0.0
                };
                points[count] = PointState {
                    r_a: arm_a,
                    r_b: arm_b,
                    c_an,
                    c_bn,
                    c_at,
                    c_bt,
                    k_n,
                    k_t,
                    target_vn,
                    jn: 0.0,
                    jt: [0.0; 2],
                };
                count += 1;
            }
            if count == 0 {
                continue;
            }
            let k_off = if count == 2 {
                let c_a0 = cross3(points[0].r_a, normal);
                let c_a1 = cross3(points[1].r_a, normal);
                let c_b0 = cross3(points[0].r_b, normal);
                let c_b1 = cross3(points[1].r_b, normal);
                motion_a.inv_mass
                    + motion_b.inv_mass
                    + dot3(c_a0, motion_a.inverse_inertia_apply(c_a1))
                    + dot3(c_b0, motion_b.inverse_inertia_apply(c_b1))
            } else {
                0.0
            };
            constraints.push(Constraint {
                a: owner_a,
                b: owner_b,
                normal,
                tangent,
                friction,
                points,
                count,
                k_off,
            });
        }
        Ok(constraints)
    }

    fn relative_velocity(&self, constraint: &Constraint, index: usize) -> [f64; 3] {
        let point = constraint.points[index];
        let velocity_a = self.motions[constraint.a].point_velocity(point.r_a);
        let velocity_b = self.motions[constraint.b].point_velocity(point.r_b);
        sub3(velocity_a, velocity_b)
    }

    fn normal_velocity(&self, constraint: &Constraint, index: usize) -> f64 {
        dot3(self.relative_velocity(constraint, index), constraint.normal)
    }

    fn tangent_velocity(&self, constraint: &Constraint, index: usize, tangent: usize) -> f64 {
        dot3(
            self.relative_velocity(constraint, index),
            constraint.tangent[tangent],
        )
    }

    fn apply_normal(&mut self, constraint: &Constraint, index: usize, impulse: f64) {
        let point = constraint.points[index];
        let normal = constraint.normal;
        let motion_a = &mut self.motions[constraint.a];
        motion_a.velocity = sub3(
            motion_a.velocity,
            scale3(normal, impulse * motion_a.inv_mass),
        );
        motion_a.angular_velocity = sub3(
            motion_a.angular_velocity,
            scale3(motion_a.inverse_inertia_apply(point.c_an), impulse),
        );
        let motion_b = &mut self.motions[constraint.b];
        motion_b.velocity = add3(
            motion_b.velocity,
            scale3(normal, impulse * motion_b.inv_mass),
        );
        motion_b.angular_velocity = add3(
            motion_b.angular_velocity,
            scale3(motion_b.inverse_inertia_apply(point.c_bn), impulse),
        );
    }

    fn apply_tangent(
        &mut self,
        constraint: &Constraint,
        index: usize,
        tangent_index: usize,
        impulse: f64,
    ) {
        let point = constraint.points[index];
        let tangent = constraint.tangent[tangent_index];
        let motion_a = &mut self.motions[constraint.a];
        motion_a.velocity = sub3(
            motion_a.velocity,
            scale3(tangent, impulse * motion_a.inv_mass),
        );
        motion_a.angular_velocity = sub3(
            motion_a.angular_velocity,
            scale3(
                motion_a.inverse_inertia_apply(point.c_at[tangent_index]),
                impulse,
            ),
        );
        let motion_b = &mut self.motions[constraint.b];
        motion_b.velocity = add3(
            motion_b.velocity,
            scale3(tangent, impulse * motion_b.inv_mass),
        );
        motion_b.angular_velocity = add3(
            motion_b.angular_velocity,
            scale3(
                motion_b.inverse_inertia_apply(point.c_bt[tangent_index]),
                impulse,
            ),
        );
    }

    #[allow(clippy::too_many_lines)]
    fn solve_constraint(&mut self, constraint: &mut Constraint) -> bool {
        let mut changed = false;
        let count = constraint.count;
        if count == 2 {
            let point_0 = constraint.points[0];
            let point_1 = constraint.points[1];
            let residual_0 = self.normal_velocity(constraint, 0) - point_0.target_vn;
            let residual_1 = self.normal_velocity(constraint, 1) - point_1.target_vn;
            let k_11 = point_0.k_n;
            let k_22 = point_1.k_n;
            let k_12 = constraint.k_off;
            let determinant = k_11 * k_22 - k_12 * k_12;
            let well_conditioned = determinant.is_finite()
                && determinant > 1e-12 * k_11.abs().max(1.0) * k_22.abs().max(1.0);
            let mut blocked = false;
            if well_conditioned {
                let delta_0 = (residual_0 * k_22 - k_12 * residual_1) / determinant;
                let delta_1 = (k_11 * residual_1 - k_12 * residual_0) / determinant;
                let next_0 = point_0.jn + delta_0;
                let next_1 = point_1.jn + delta_1;
                if delta_0.is_finite() && delta_1.is_finite() && next_0 >= 0.0 && next_1 >= 0.0 {
                    if delta_0 != 0.0 {
                        self.apply_normal(constraint, 0, delta_0);
                        constraint.points[0].jn = next_0;
                        changed = true;
                    }
                    if delta_1 != 0.0 {
                        self.apply_normal(constraint, 1, delta_1);
                        constraint.points[1].jn = next_1;
                        changed = true;
                    }
                    blocked = true;
                }
            }
            if !blocked {
                for index in 0..2 {
                    let residual = self.normal_velocity(constraint, index)
                        - constraint.points[index].target_vn;
                    let delta = residual / constraint.points[index].k_n;
                    let next = (constraint.points[index].jn + delta).max(0.0);
                    let apply = next - constraint.points[index].jn;
                    if apply != 0.0 {
                        self.apply_normal(constraint, index, apply);
                        constraint.points[index].jn = next;
                        changed = true;
                    }
                }
            }
        } else if count == 1 {
            let residual = self.normal_velocity(constraint, 0) - constraint.points[0].target_vn;
            let delta = residual / constraint.points[0].k_n;
            let next = (constraint.points[0].jn + delta).max(0.0);
            let apply = next - constraint.points[0].jn;
            if apply != 0.0 {
                self.apply_normal(constraint, 0, apply);
                constraint.points[0].jn = next;
                changed = true;
            }
        }
        if constraint.friction > 0.0 {
            for index in 0..count {
                let slip_0 = self.tangent_velocity(constraint, index, 0);
                let slip_1 = self.tangent_velocity(constraint, index, 1);
                let point = constraint.points[index];
                let candidate_0 = point.jt[0] + slip_0 / point.k_t[0];
                let candidate_1 = point.jt[1] + slip_1 / point.k_t[1];
                let limit = constraint.friction * point.jn;
                let magnitude = libm::hypot(candidate_0, candidate_1);
                let (next_0, next_1) = if magnitude > limit && magnitude > 0.0 {
                    let scale = limit / magnitude;
                    (candidate_0 * scale, candidate_1 * scale)
                } else {
                    (candidate_0, candidate_1)
                };
                let apply_0 = next_0 - point.jt[0];
                let apply_1 = next_1 - point.jt[1];
                if apply_0 != 0.0 {
                    self.apply_tangent(constraint, index, 0, apply_0);
                    constraint.points[index].jt[0] = next_0;
                    changed = true;
                }
                if apply_1 != 0.0 {
                    self.apply_tangent(constraint, index, 1, apply_1);
                    constraint.points[index].jt[1] = next_1;
                    changed = true;
                }
            }
        }
        changed
    }

    fn solve_contacts(&mut self, constraints: &mut [Constraint], iterations: usize) {
        for _ in 0..iterations {
            let mut changed = false;
            for constraint in constraints.iter_mut() {
                changed |= self.solve_constraint(constraint);
            }
            if !changed {
                break;
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn settle(&mut self, constraints: &[Constraint], gravity: [f64; 3]) {
        let count = self.motions.len();
        if constraints.is_empty() {
            for motion in &mut self.motions[1..] {
                motion.sleeping = false;
            }
            return;
        }
        let mut supported = vec![false; count];
        supported[WORLD] = true;
        let zero_gravity = gravity == [0.0; 3];
        for _ in 0..count {
            let mut changed = false;
            for constraint in constraints {
                let slope = dot3(constraint.normal, gravity);
                if supported[constraint.b]
                    && !supported[constraint.a]
                    && (slope > 0.0 || zero_gravity)
                {
                    supported[constraint.a] = true;
                    changed = true;
                }
                if supported[constraint.a]
                    && !supported[constraint.b]
                    && (slope < 0.0 || zero_gravity)
                {
                    supported[constraint.b] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        // A body only sleeps when the contact wrench about gravity balances:
        // a single off-axis contact (tilted capsule on one endcap, or contacts
        // all on one side of the centre of mass) keeps rotating; contact-band
        // points are included so a capsule hovering inside the tolerance band
        // with contact points on opposite sides of its centre can sleep.
        let mut contact_points = vec![0usize; count];
        let mut torques: Vec<Vec<[f64; 3]>> = vec![Vec::new(); count];
        for constraint in constraints {
            let normal = constraint.normal;
            for index in 0..constraint.count {
                let point = constraint.points[index];
                contact_points[constraint.a] += 1;
                torques[constraint.a].push(neg3(cross3(point.r_a, normal)));
                if constraint.b != WORLD {
                    contact_points[constraint.b] += 1;
                    torques[constraint.b].push(cross3(point.r_b, normal));
                }
            }
        }
        for (index, (motion, rest)) in self.motions.iter_mut().zip(supported).enumerate().skip(1) {
            let tolerance = 1e-6 * motion.sleep_radius.max(1.0);
            let balanced =
                contact_points[index] >= 1 && wrench_balanced(&torques[index], tolerance);
            motion.sleeping = rest && balanced && motion.sleep_speed() <= SLEEP_LINEAR_VELOCITY_3D;
            if motion.sleeping {
                motion.velocity = [0.0; 3];
                motion.angular_velocity = [0.0; 3];
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn contact_advance_limit(&self, remaining: f64) -> f64 {
        let mut limit = remaining;
        for (a, b) in self.broadphase(0.0, self.tolerance_margin) {
            let shape_a = self.shape_at(a);
            let shape_b = self.shape_at(b);
            let Some(capsule) = shape_a.as_capsule() else {
                continue;
            };
            let proximity = capsule_shape_proximity(capsule, shape_b);
            if proximity.gap > self.sweep_band(shape_a, shape_b) {
                continue;
            }
            let (_, velocity_a, angular_a) = self.part_kinematics(a);
            let (_, velocity_b, angular_b) = self.part_kinematics(b);
            let closing = norm3(sub3(velocity_a, velocity_b))
                + shape_a.bounding_radius() * norm3(angular_a)
                + shape_b.bounding_radius() * norm3(angular_b);
            if closing <= 0.0 || !closing.is_finite() {
                continue;
            }
            let allowance = shape_a.min_feature().min(shape_b.min_feature());
            if allowance > 0.0 && allowance.is_finite() {
                limit = limit.min(allowance / closing);
            }
        }
        limit
    }

    #[allow(clippy::too_many_lines)]
    fn earliest_impact(&self, remaining: f64) -> Option<f64> {
        let mut earliest: Option<f64> = None;
        for (a, b) in self.broadphase(remaining, self.tolerance_margin) {
            let shape_a = self.shape_at(a);
            let shape_b = self.shape_at(b);
            let Some(capsule) = shape_a.as_capsule() else {
                continue;
            };
            let proximity = capsule_shape_proximity(capsule, shape_b);
            if proximity.gap <= self.sweep_band(shape_a, shape_b) {
                continue;
            }
            let sweep_target = self.sweep_target(shape_a, shape_b);
            let (Some(sweep_a), Some(sweep_b)) =
                (self.part_sweep_shape(a), self.part_sweep_shape(b))
            else {
                continue;
            };
            let axes = candidate_sweep_axes(&sweep_a, &sweep_b, Some(proximity.normal));
            match swept_pair_bound(
                &sweep_a,
                &sweep_b,
                Some(proximity.normal),
                &axes,
                remaining,
                sweep_target,
            ) {
                SweptBound::Separated => {}
                SweptBound::Lower(time) => {
                    let candidate = time.max(0.0);
                    earliest = Some(match earliest {
                        Some(current) => current.min(candidate),
                        None => candidate,
                    });
                }
            }
        }
        earliest
    }

    fn run(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        continuous: bool,
    ) -> Result<(), OrientedCapsule3dError> {
        if !continuous {
            self.advance(dt)?;
            self.project_positions(iterations)?;
            let mut constraints = self.collect_contacts()?;
            self.solve_contacts(&mut constraints, iterations);
            self.settle(&constraints, gravity);
            return Ok(());
        }
        let mut remaining = dt;
        for _ in 0..MAX_IMPACTS_3D {
            self.project_positions(iterations)?;
            let mut constraints = self.collect_contacts()?;
            self.solve_contacts(&mut constraints, iterations);
            if remaining <= 0.0 {
                self.settle(&constraints, gravity);
                return Ok(());
            }
            let contact_limit = self.contact_advance_limit(remaining);
            let impact = self.earliest_impact(remaining);
            let advance = match impact {
                Some(time) if time > 0.0 => time.min(contact_limit).min(remaining),
                Some(_) => (remaining * 1e-9).max(f64::MIN_POSITIVE).min(remaining),
                None => contact_limit.min(remaining),
            };
            if advance <= 0.0 || !advance.is_finite() {
                return Err(OrientedCapsule3dError::Capacity);
            }
            self.advance(advance)?;
            remaining = (remaining - advance).max(0.0);
        }
        Err(OrientedCapsule3dError::Capacity)
    }

    fn publish(&self, bodies: &mut [OrientedCapsuleBody3D]) -> Result<(), OrientedCapsule3dError> {
        if self.motions[1..].iter().any(|motion| !motion.finite()) {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        for (body, motion) in bodies.iter_mut().zip(&self.motions[1..]) {
            if !finite3(motion.center)
                || !finite3(motion.velocity)
                || !finite3(motion.axis)
                || !finite3(motion.angular_velocity)
                || !is_unit_quaternion(motion.orientation)
            {
                return Err(OrientedCapsule3dError::InvalidBody);
            }
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.axis = motion.axis;
            body.orientation = motion.orientation;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_and_step(
    bodies: &mut [OrientedCapsuleBody3D],
    boxes: &[StaticBox3D],
    oriented_boxes: &[StaticOrientedBox3D],
    capsules: &[StaticOrientedCapsule3D],
    spheres: &[StaticSphere3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), OrientedCapsule3dError> {
    if bodies.len() > MAX_BODIES_3D
        || boxes.len() > MAX_BODIES_3D
        || oriented_boxes.len() > MAX_BODIES_3D
        || capsules.len() > MAX_BODIES_3D
        || spheres.len() > MAX_BODIES_3D
    {
        return Err(OrientedCapsule3dError::Capacity);
    }
    if bodies.iter().any(|body| !body.valid())
        || boxes.iter().any(|fixed| !static_box_valid(fixed))
        || oriented_boxes.iter().any(|fixed| !fixed.valid())
        || capsules.iter().any(|fixed| !fixed.valid())
        || spheres.iter().any(|fixed| !static_sphere_valid(fixed))
    {
        return Err(OrientedCapsule3dError::InvalidBody);
    }
    let mut world = World3::build(bodies, boxes, oriented_boxes, capsules, spheres)?;
    world.prepare(gravity, dt, iterations)?;
    world.run(gravity, dt, iterations, continuous)?;
    world.publish(bodies)
}

/// Advances oriented capsule bodies with full 3D angular dynamics against
/// axis-aligned boxes, oriented boxes, static capsules, static spheres and each
/// other.
///
/// `continuous = false` integrates the whole tick and resolves contacts at the
/// final pose. `continuous = true` advances to conservative impact lower bounds,
/// resolves contacts and continues with the remaining time; see the module docs
/// for the sweep guarantees. Inputs are validated before any body is modified;
/// an error leaves the body slice unchanged.
///
/// # Errors
/// Returns [`OrientedCapsule3dError::Capacity`] when a body/static/contact/
/// impact budget is exceeded, [`OrientedCapsule3dError::InvalidBody`] for
/// malformed bodies, statics or non-finite motion, and
/// [`OrientedCapsule3dError::InvalidConfig`] for a bad timestep, gravity or
/// iteration count.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_capsules_3d(
    bodies: &mut [OrientedCapsuleBody3D],
    boxes: &[StaticBox3D],
    oriented_boxes: &[StaticOrientedBox3D],
    capsules: &[StaticOrientedCapsule3D],
    spheres: &[StaticSphere3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedCapsule3dError> {
    validate_and_step(
        bodies,
        boxes,
        oriented_boxes,
        capsules,
        spheres,
        gravity,
        dt,
        iterations,
        false,
    )
}

/// Continuous variant of [`step_oriented_capsules_3d`] with conservative swept
/// CCD for fast or rotating capsules against boxes, static capsules, static
/// spheres and other dynamic capsules.
///
/// # Errors
/// Same validation and capacity errors as [`step_oriented_capsules_3d`].
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_capsules_3d_ccd(
    bodies: &mut [OrientedCapsuleBody3D],
    boxes: &[StaticBox3D],
    oriented_boxes: &[StaticOrientedBox3D],
    capsules: &[StaticOrientedCapsule3D],
    spheres: &[StaticSphere3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedCapsule3dError> {
    validate_and_step(
        bodies,
        boxes,
        oriented_boxes,
        capsules,
        spheres,
        gravity,
        dt,
        iterations,
        true,
    )
}
