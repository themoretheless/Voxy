//! Oriented 3D stepping loop: sequential impulse contacts with world-space
//! angular terms, friction, position correction, sleeping and continuous
//! collision advancement.
//!
//! The core step advances oriented boxes. [`step_oriented_scene_3d`] extends
//! the same world with dynamic and static spheres so a box/sphere scene can be
//! simulated in one pass: sphere-OBB and sphere-sphere contacts share the
//! sequential-impulse solver and the rolling sphere carries its full angular
//! state. [`step_oriented_scene_with_capsules_3d`] additionally adds dynamic and
//! static oriented capsules: capsule-capsule, capsule-OBB and capsule-sphere
//! contacts use the exact manifolds of `oriented_capsule_3d`, capsule bodies
//! carry solid-capsule inertia and angular state, and capsule sweeps use a
//! conservative closing-rate bound. Sphere sweeps use the same conservative
//! bound (a sphere's rotation does not change its shape). The box-only entry
//! points keep their original behaviour and ordering.
use super::body::{ObbBody3D, StaticObb3D};
use super::geometry::Obb3;
use super::mixed::{
    OrientedBodies3D, OrientedStatics3D, Shape3, WorldShape3, mixed_closing_bound,
    near_contact_band, pair_contact_tolerance, pair_gap, pair_manifold, pair_sweep_time,
};
use super::quat::{advance_orientation, quat_is_unit};
use super::queries::rotation_rate_bound_3d;
use super::{
    CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR, MAX_BODIES_3D, MAX_CONTACTS_3D, MAX_IMPACTS_3D,
    Oriented3dError, RESTITUTION_VELOCITY_THRESHOLD, SLEEP_LINEAR_VELOCITY_3D, sleep_speed_3d,
};
use crate::math::{add, cholesky_solve_in_place, cross, dot, finite3, norm, scale, sub};
use crate::oriented_capsule_3d::{
    OrientedCapsule3, OrientedCapsuleBody3D, StaticOrientedCapsule3D, capsule_inertia_3d,
    quaternion_axis, quaternion_from_y_axis,
};
use crate::sphere_3d::{StaticSphere3D, solid_sphere_inertia, solid_sphere_inverse_inertia};

const WORLD: usize = 0;

/// Broad-phase margin factor applied on both sides of every swept AABB.
///
/// A pair inside the near-contact band has SAT gap at most the thinner
/// participant's smallest half extent, but its enclosing AABB gap can be much
/// larger: for vertex-vertex separation the world-axis projection gap can
/// exceed the SAT gap (an edge-edge or face axis) by up to `3 + 2*sqrt(3)`
/// times the largest half extent. Both boxes are expanded by the margin, so
/// half of that bound (`~3.232 * extent`) is enough; `3.25 * extent` keeps every
/// near-contact pair in the broad phase, including edge-edge-separated pairs.
const BROADPHASE_MARGIN_FACTOR: f64 = 3.25;

#[derive(Clone, Copy, Debug)]
struct Motion3 {
    center: [f64; 3],
    velocity: [f64; 3],
    orientation: [f64; 4],
    angular_velocity: [f64; 3],
    inv_mass: f64,
    local_inv_inertia: [f64; 3],
    sleep_radius: f64,
    sleeping: bool,
}

impl Default for Motion3 {
    fn default() -> Self {
        Self {
            center: [0.0; 3],
            velocity: [0.0; 3],
            orientation: [0.0, 0.0, 0.0, 1.0],
            angular_velocity: [0.0; 3],
            inv_mass: 0.0,
            local_inv_inertia: [0.0; 3],
            sleep_radius: 0.0,
            sleeping: false,
        }
    }
}

impl Motion3 {
    /// Applies the world inverse inertia tensor to a world torque impulse.
    fn apply_inverse_inertia(&self, torque: [f64; 3]) -> [f64; 3] {
        if self.inv_mass == 0.0 {
            return [0.0; 3];
        }
        let inverse = super::quat::quat_conjugate(self.orientation);
        let local = super::quat::quat_rotate(inverse, torque);
        let scaled = [
            local[0] * self.local_inv_inertia[0],
            local[1] * self.local_inv_inertia[1],
            local[2] * self.local_inv_inertia[2],
        ];
        super::quat::quat_rotate(self.orientation, scaled)
    }

    fn point_velocity(&self, arm: [f64; 3]) -> [f64; 3] {
        add(self.velocity, cross(self.angular_velocity, arm))
    }

    fn valid(&self) -> bool {
        finite3(self.center)
            && finite3(self.velocity)
            && finite3(self.angular_velocity)
            && quat_is_unit(self.orientation)
            && self.inv_mass.is_finite()
            && self.inv_mass >= 0.0
            && self
                .local_inv_inertia
                .iter()
                .all(|value| value.is_finite() && *value >= 0.0)
    }
}

#[derive(Clone, Copy, Debug)]
struct Part3 {
    /// Index into `World3::motions`; `0` is the fixed world.
    owner: usize,
    /// Static world centre; dynamic parts use their motion centre.
    center: [f64; 3],
    shape: Shape3,
    /// Static world orientation; dynamic parts use their motion orientation.
    rotation: [f64; 4],
    restitution: f64,
    friction: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct PointState {
    position: [f64; 3],
    r_a: [f64; 3],
    r_b: [f64; 3],
    a_cross_n: [f64; 3],
    b_cross_n: [f64; 3],
    a_n: [f64; 3],
    b_n: [f64; 3],
    a_t1: [f64; 3],
    b_t1: [f64; 3],
    a_t2: [f64; 3],
    b_t2: [f64; 3],
    k_n: f64,
    k_t11: f64,
    k_t12: f64,
    k_t22: f64,
    target_vn: f64,
    jn: f64,
    jt: [f64; 2],
}

#[derive(Clone, Copy, Debug)]
struct Constraint {
    a: usize,
    b: usize,
    normal: [f64; 3],
    t1: [f64; 3],
    t2: [f64; 3],
    friction: f64,
    points: [PointState; 4],
    count: usize,
}

struct World3 {
    motions: Vec<Motion3>,
    parts: Vec<Part3>,
    tolerance_margin: f64,
    /// Number of leading dynamic motions that are boxes.
    box_count: usize,
    /// Number of dynamic motions after the boxes that are spheres; the
    /// remaining motions are capsules.
    sphere_count: usize,
}

/// Deterministic orthonormal tangent basis `(t1, t2)` perpendicular to a unit
/// normal, with `t1 x t2 = normal`.
fn tangent_basis(normal: [f64; 3]) -> ([f64; 3], [f64; 3]) {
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

fn distance_point_segment_2d(point: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let edge = [b[0] - a[0], b[1] - a[1]];
    let length_squared = edge[0] * edge[0] + edge[1] * edge[1];
    let t = if length_squared > 0.0 {
        (((point[0] - a[0]) * edge[0] + (point[1] - a[1]) * edge[1]) / length_squared)
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = [a[0] + edge[0] * t, a[1] + edge[1] * t];
    libm::hypot(point[0] - closest[0], point[1] - closest[1])
}

fn cross_2d(origin: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - origin[0]) * (b[1] - origin[1]) - (a[1] - origin[1]) * (b[0] - origin[0])
}

fn convex_hull_2d(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted: Vec<[f64; 2]> = points
        .iter()
        .copied()
        .filter(|point| point[0].is_finite() && point[1].is_finite())
        .collect();
    sorted.sort_by(|left, right| {
        left[0]
            .total_cmp(&right[0])
            .then_with(|| left[1].total_cmp(&right[1]))
    });
    sorted.dedup_by(|left, right| left[0] == right[0] && left[1] == right[1]);
    if sorted.len() <= 2 {
        return sorted;
    }
    let mut lower: Vec<[f64; 2]> = Vec::new();
    for &point in &sorted {
        while lower.len() >= 2
            && cross_2d(lower[lower.len() - 2], lower[lower.len() - 1], point) <= 0.0
        {
            lower.pop();
        }
        lower.push(point);
    }
    let mut upper: Vec<[f64; 2]> = Vec::new();
    for &point in sorted.iter().rev() {
        while upper.len() >= 2
            && cross_2d(upper[upper.len() - 2], upper[upper.len() - 1], point) <= 0.0
        {
            upper.pop();
        }
        upper.push(point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn point_in_convex_hull(hull: &[[f64; 2]], point: [f64; 2], tolerance: f64) -> bool {
    match hull.len() {
        0 => false,
        1 => libm::hypot(point[0] - hull[0][0], point[1] - hull[0][1]) <= tolerance,
        2 => distance_point_segment_2d(point, hull[0], hull[1]) <= tolerance,
        _ => {
            for index in 0..hull.len() {
                let a = hull[index];
                let b = hull[(index + 1) % hull.len()];
                let edge = [b[0] - a[0], b[1] - a[1]];
                let relative = [point[0] - a[0], point[1] - a[1]];
                let side = edge[0] * relative[1] - edge[1] * relative[0];
                let length = libm::hypot(edge[0], edge[1]);
                if side < -tolerance * length {
                    return false;
                }
            }
            true
        }
    }
}

fn gravity_plane_basis(gravity: [f64; 3]) -> Option<([f64; 3], [f64; 3])> {
    let magnitude = norm(gravity);
    if !magnitude.is_finite() || magnitude == 0.0 {
        return None;
    }
    let unit_gravity = scale(gravity, 1.0 / magnitude);
    let reference = if unit_gravity[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let raw = cross(unit_gravity, reference);
    let length = norm(raw);
    if !length.is_finite() || length == 0.0 {
        return None;
    }
    let e1 = scale(raw, 1.0 / length);
    let e2 = cross(unit_gravity, e1);
    Some((e1, e2))
}

impl World3 {
    #[allow(clippy::too_many_lines)]
    fn build(
        bodies: &OrientedBodies3D<'_>,
        capsules: &[OrientedCapsuleBody3D],
        statics: &OrientedStatics3D<'_>,
        static_capsules: &[StaticOrientedCapsule3D],
    ) -> Result<Self, Oriented3dError> {
        let dynamic_count = bodies.boxes.len() + bodies.spheres.len() + capsules.len();
        let static_count = statics.boxes.len() + statics.spheres.len() + static_capsules.len();
        let mut motions = Vec::with_capacity(dynamic_count + 1);
        motions.push(Motion3::default());
        let mut parts = Vec::with_capacity(dynamic_count + static_count);
        let mut extent = 0.0_f64;
        for body in bodies.boxes.iter() {
            let diagonal = super::geometry::box_inertia_diagonal_3d(body.mass, body.half_extents);
            let inv_mass = body.mass.recip();
            let local_inv_inertia = [
                diagonal[0].recip(),
                diagonal[1].recip(),
                diagonal[2].recip(),
            ];
            if !inv_mass.is_finite()
                || inv_mass <= 0.0
                || !diagonal
                    .iter()
                    .all(|value| value.is_finite() && *value > 0.0)
                || !local_inv_inertia
                    .iter()
                    .all(|value| value.is_finite() && *value > 0.0)
            {
                return Err(Oriented3dError::InvalidBody);
            }
            let owner = motions.len();
            let sleep_radius = body.half_extents[0]
                .max(body.half_extents[1])
                .max(body.half_extents[2]);
            motions.push(Motion3 {
                center: body.center,
                velocity: body.velocity,
                orientation: body.orientation,
                angular_velocity: body.angular_velocity,
                inv_mass,
                local_inv_inertia,
                sleep_radius,
                sleeping: body.sleeping,
            });
            parts.push(Part3 {
                owner,
                center: [0.0; 3],
                shape: Shape3::Obb {
                    half_extents: body.half_extents,
                },
                rotation: [0.0, 0.0, 0.0, 1.0],
                restitution: body.restitution,
                friction: body.friction,
            });
            extent = extent
                .max(body.half_extents[0])
                .max(body.half_extents[1])
                .max(body.half_extents[2]);
        }
        for body in bodies.spheres.iter() {
            let inertia = solid_sphere_inertia(body.mass, body.radius);
            let inverse_inertia = solid_sphere_inverse_inertia(body.mass, body.radius);
            if !inertia.is_finite()
                || inertia <= 0.0
                || !inverse_inertia.is_finite()
                || inverse_inertia <= 0.0
            {
                return Err(Oriented3dError::InvalidBody);
            }
            let owner = motions.len();
            motions.push(Motion3 {
                center: body.center,
                velocity: body.velocity,
                orientation: body.orientation,
                angular_velocity: body.angular_velocity,
                inv_mass: body.mass.recip(),
                local_inv_inertia: [inverse_inertia; 3],
                sleep_radius: body.radius,
                sleeping: body.sleeping,
            });
            parts.push(Part3 {
                owner,
                center: [0.0; 3],
                shape: Shape3::Sphere {
                    radius: body.radius,
                },
                rotation: [0.0, 0.0, 0.0, 1.0],
                restitution: body.restitution,
                friction: body.friction,
            });
            extent = extent.max(body.radius);
        }
        for body in capsules {
            // `axis` is authoritative for capsule geometry, matching
            // `oriented_capsule_3d`: normalize it and resynchronise a stale
            // orientation before building the motion and contact shapes.
            let mut body = *body;
            if !body.sync_orientation_from_axis() {
                return Err(Oriented3dError::InvalidBody);
            }
            let inertia = capsule_inertia_3d(body.mass, body.half_segment, body.radius);
            let inv_mass = body.mass.recip();
            let local_inv_inertia = [
                inertia.perpendicular.recip(),
                inertia.axial.recip(),
                inertia.perpendicular.recip(),
            ];
            if !inv_mass.is_finite()
                || inv_mass <= 0.0
                || !inertia.axial.is_finite()
                || inertia.axial <= 0.0
                || !inertia.perpendicular.is_finite()
                || inertia.perpendicular <= 0.0
                || !local_inv_inertia
                    .iter()
                    .all(|value| value.is_finite() && *value > 0.0)
            {
                return Err(Oriented3dError::InvalidBody);
            }
            let owner = motions.len();
            motions.push(Motion3 {
                center: body.center,
                velocity: body.velocity,
                orientation: body.orientation,
                angular_velocity: body.angular_velocity,
                inv_mass,
                local_inv_inertia,
                sleep_radius: body.half_segment + body.radius,
                sleeping: body.sleeping,
            });
            parts.push(Part3 {
                owner,
                center: [0.0; 3],
                shape: Shape3::Capsule {
                    half_segment: body.half_segment,
                    radius: body.radius,
                },
                rotation: [0.0, 0.0, 0.0, 1.0],
                restitution: body.restitution,
                friction: body.friction,
            });
            extent = extent.max(body.half_segment + body.radius);
        }
        for fixed in statics.boxes {
            parts.push(Part3 {
                owner: WORLD,
                center: fixed.center,
                shape: Shape3::Obb {
                    half_extents: fixed.half_extents,
                },
                rotation: fixed.rotation,
                restitution: fixed.restitution,
                friction: fixed.friction,
            });
            extent = extent
                .max(fixed.half_extents[0])
                .max(fixed.half_extents[1])
                .max(fixed.half_extents[2]);
        }
        for fixed in statics.spheres {
            parts.push(Part3 {
                owner: WORLD,
                center: fixed.center,
                shape: Shape3::Sphere {
                    radius: fixed.radius,
                },
                rotation: [0.0, 0.0, 0.0, 1.0],
                restitution: fixed.restitution,
                friction: fixed.friction,
            });
            extent = extent.max(fixed.radius);
        }
        for fixed in static_capsules {
            parts.push(Part3 {
                owner: WORLD,
                center: fixed.center,
                shape: Shape3::Capsule {
                    half_segment: fixed.half_segment,
                    radius: fixed.radius,
                },
                // The capsule core stores a symmetry axis; its orientation is
                // the deterministic shortest-arc quaternion mapping local +Y
                // onto that axis.
                rotation: quaternion_from_y_axis(fixed.axis),
                restitution: fixed.restitution,
                friction: fixed.friction,
            });
            extent = extent.max(fixed.half_segment + fixed.radius);
        }
        Ok(Self {
            motions,
            parts,
            // The broad phase must include every pair inside the near-contact
            // band and the contact tolerance. An AABB gap can exceed the SAT
            // gap for vertex-vertex separation, so the margin is sized from the
            // rigorous world-axis bound rather than the SAT gap alone (see
            // `BROADPHASE_MARGIN_FACTOR`). Both boxes are expanded, so the
            // effective band is twice this margin.
            tolerance_margin: ((CONTACT_TOLERANCE_FACTOR + CONTACT_SKIN_FACTOR) * extent)
                .max(BROADPHASE_MARGIN_FACTOR * extent),
            box_count: bodies.boxes.len(),
            sphere_count: bodies.spheres.len(),
        })
    }

    fn world_shape(&self, part: usize) -> WorldShape3 {
        let reference = self.parts[part];
        let (center, rotation) = if reference.owner == WORLD {
            (reference.center, reference.rotation)
        } else {
            let motion = self.motions[reference.owner];
            (motion.center, motion.orientation)
        };
        match reference.shape {
            Shape3::Obb { half_extents } => WorldShape3::Obb(Obb3 {
                center,
                half_extents,
                rotation,
            }),
            Shape3::Sphere { radius } => WorldShape3::Sphere { center, radius },
            Shape3::Capsule {
                half_segment,
                radius,
            } => WorldShape3::Capsule(OrientedCapsule3 {
                center,
                axis: quaternion_axis(rotation),
                half_segment,
                radius,
            }),
        }
    }

    /// `(center, velocity, angular_velocity, orientation, shape)`.
    fn part_kinematics(&self, part: usize) -> ([f64; 3], [f64; 3], [f64; 3], [f64; 4], Shape3) {
        let reference = self.parts[part];
        if reference.owner == WORLD {
            (
                reference.center,
                [0.0; 3],
                [0.0; 3],
                reference.rotation,
                reference.shape,
            )
        } else {
            let motion = self.motions[reference.owner];
            (
                motion.center,
                motion.velocity,
                motion.angular_velocity,
                motion.orientation,
                reference.shape,
            )
        }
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
            let (center, velocity, angular_velocity, orientation, shape) =
                self.part_kinematics(index);
            let extent = shape.aabb_half(orientation);
            let (sweep_x, sweep_y, sweep_z) = if sweep_time > 0.0 {
                let radius = shape.sweep_radius();
                let rotation = norm(angular_velocity) * radius * sweep_time;
                (
                    velocity[0].abs() * sweep_time + rotation,
                    velocity[1].abs() * sweep_time + rotation,
                    velocity[2].abs() * sweep_time + rotation,
                )
            } else {
                (0.0, 0.0, 0.0)
            };
            min_x[index] = center[0] - extent[0] - sweep_x - margin;
            max_x[index] = center[0] + extent[0] + sweep_x + margin;
            min_y[index] = center[1] - extent[1] - sweep_y - margin;
            max_y[index] = center[1] + extent[1] + sweep_y + margin;
            min_z[index] = center[2] - extent[2] - sweep_z - margin;
            max_z[index] = center[2] + extent[2] + sweep_z + margin;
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
                if min_y[other] > max_y[index] || min_y[index] > max_y[other] {
                    continue;
                }
                if min_z[other] > max_z[index] || min_z[index] > max_z[other] {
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
    ) -> Result<(), Oriented3dError> {
        if !finite3(gravity)
            || !dt.is_finite()
            || dt <= 0.0
            || dt > 1.0
            || !(1..=64).contains(&iterations)
        {
            return Err(Oriented3dError::InvalidConfig);
        }
        for motion in &mut self.motions[1..] {
            let speed = sleep_speed_3d(
                motion.velocity,
                motion.angular_velocity,
                motion.sleep_radius,
            );
            if motion.sleeping && speed <= SLEEP_LINEAR_VELOCITY_3D {
                motion.velocity = [0.0; 3];
                motion.angular_velocity = [0.0; 3];
            } else {
                motion.velocity[0] += gravity[0] * dt;
                motion.velocity[1] += gravity[1] * dt;
                motion.velocity[2] += gravity[2] * dt;
            }
            if !motion.valid() {
                return Err(Oriented3dError::InvalidBody);
            }
        }
        Ok(())
    }

    fn advance(&mut self, time: f64) -> Result<(), Oriented3dError> {
        for motion in &mut self.motions[1..] {
            motion.center[0] += motion.velocity[0] * time;
            motion.center[1] += motion.velocity[1] * time;
            motion.center[2] += motion.velocity[2] * time;
            if motion.angular_velocity != [0.0, 0.0, 0.0] && time != 0.0 {
                motion.orientation =
                    advance_orientation(motion.orientation, motion.angular_velocity, time)
                        .ok_or(Oriented3dError::InvalidBody)?;
            }
            if !motion.valid() {
                return Err(Oriented3dError::InvalidBody);
            }
        }
        Ok(())
    }

    /// Linear position correction along the contact normal (penetration split
    /// by inverse mass). Rotational correction is not applied; tilt is resolved
    /// by the angular contact impulses and gravity torque.
    fn project_positions(&mut self, iterations: usize) {
        for _ in 0..iterations {
            let pairs = self.contact_pairs();
            let mut corrected = false;
            for (a, b) in pairs {
                let shape_a = self.world_shape(a);
                let shape_b = self.world_shape(b);
                let tolerance = pair_contact_tolerance(self.parts[a].shape, self.parts[b].shape);
                let Some(manifold) = pair_manifold(shape_a, shape_b, tolerance) else {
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
                let owner_a = self.parts[a].owner;
                let owner_b = self.parts[b].owner;
                let inv_a = self.motions[owner_a].inv_mass;
                let inv_b = self.motions[owner_b].inv_mass;
                let total = inv_a + inv_b;
                if total <= 0.0 || !total.is_finite() {
                    continue;
                }
                let scale = penetration / total;
                let normal = manifold.normal;
                if inv_a > 0.0 {
                    let motion = &mut self.motions[owner_a];
                    motion.center[0] -= normal[0] * scale * inv_a;
                    motion.center[1] -= normal[1] * scale * inv_a;
                    motion.center[2] -= normal[2] * scale * inv_a;
                    corrected = true;
                }
                if inv_b > 0.0 {
                    let motion = &mut self.motions[owner_b];
                    motion.center[0] += normal[0] * scale * inv_b;
                    motion.center[1] += normal[1] * scale * inv_b;
                    motion.center[2] += normal[2] * scale * inv_b;
                    corrected = true;
                }
            }
            if !corrected {
                break;
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn collect_contacts(&self) -> Result<Vec<Constraint>, Oriented3dError> {
        let mut constraints = Vec::new();
        for (a, b) in self.contact_pairs() {
            let shape_a = self.world_shape(a);
            let shape_b = self.world_shape(b);
            let tolerance = pair_contact_tolerance(self.parts[a].shape, self.parts[b].shape);
            let Some(manifold) = pair_manifold(shape_a, shape_b, tolerance) else {
                continue;
            };
            let owner_a = self.parts[a].owner;
            let owner_b = self.parts[b].owner;
            let restitution = self.parts[a].restitution.max(self.parts[b].restitution);
            // A fixed surface prescribes tangential friction, matching the 2D
            // solver and the legacy 3D material rule; two dynamic bodies use
            // the larger friction.
            let friction = if owner_b == WORLD {
                self.parts[b].friction
            } else if owner_a == WORLD {
                self.parts[a].friction
            } else {
                self.parts[a].friction.max(self.parts[b].friction)
            };
            if constraints.len() >= MAX_CONTACTS_3D {
                return Err(Oriented3dError::Capacity);
            }
            let motion_a = self.motions[owner_a];
            let motion_b = self.motions[owner_b];
            let normal = manifold.normal;
            let (t1, t2) = tangent_basis(normal);
            let inv_sum = motion_a.inv_mass + motion_b.inv_mass;
            let mut points = [PointState::default(); 4];
            let mut count = 0usize;
            for index in 0..manifold.count {
                let contact = manifold.points[index];
                if !finite3(contact.position) || !contact.penetration.is_finite() {
                    return Err(Oriented3dError::InvalidBody);
                }
                let arm_a = sub(contact.position, motion_a.center);
                let arm_b = if owner_b == WORLD {
                    [0.0; 3]
                } else {
                    sub(contact.position, motion_b.center)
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
                    return Err(Oriented3dError::InvalidBody);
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
                points[count] = PointState {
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
            constraints.push(Constraint {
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
        Ok(constraints)
    }

    fn normal_velocity(&self, constraint: &Constraint, index: usize) -> f64 {
        let point = constraint.points[index];
        let velocity_a = self.motions[constraint.a].point_velocity(point.r_a);
        let velocity_b = self.motions[constraint.b].point_velocity(point.r_b);
        dot(sub(velocity_a, velocity_b), constraint.normal)
    }

    fn tangent_velocity(&self, constraint: &Constraint, index: usize) -> [f64; 2] {
        let point = constraint.points[index];
        let velocity_a = self.motions[constraint.a].point_velocity(point.r_a);
        let velocity_b = self.motions[constraint.b].point_velocity(point.r_b);
        let relative = sub(velocity_a, velocity_b);
        [dot(relative, constraint.t1), dot(relative, constraint.t2)]
    }

    fn apply_normal(&mut self, constraint: &Constraint, index: usize, impulse: f64) {
        let point = constraint.points[index];
        let normal = constraint.normal;
        let motion_a = &mut self.motions[constraint.a];
        motion_a.velocity = sub(
            motion_a.velocity,
            scale(normal, impulse * motion_a.inv_mass),
        );
        motion_a.angular_velocity = sub(motion_a.angular_velocity, scale(point.a_n, impulse));
        let motion_b = &mut self.motions[constraint.b];
        motion_b.velocity = add(
            motion_b.velocity,
            scale(normal, impulse * motion_b.inv_mass),
        );
        motion_b.angular_velocity = add(motion_b.angular_velocity, scale(point.b_n, impulse));
    }

    fn apply_tangent(&mut self, constraint: &Constraint, index: usize, impulse: [f64; 2]) {
        let point = constraint.points[index];
        let vector = add(
            scale(constraint.t1, impulse[0]),
            scale(constraint.t2, impulse[1]),
        );
        let motion_a = &mut self.motions[constraint.a];
        motion_a.velocity = sub(motion_a.velocity, scale(vector, motion_a.inv_mass));
        motion_a.angular_velocity = sub(
            motion_a.angular_velocity,
            add(scale(point.a_t1, impulse[0]), scale(point.a_t2, impulse[1])),
        );
        let motion_b = &mut self.motions[constraint.b];
        motion_b.velocity = add(motion_b.velocity, scale(vector, motion_b.inv_mass));
        motion_b.angular_velocity = add(
            motion_b.angular_velocity,
            add(scale(point.b_t1, impulse[0]), scale(point.b_t2, impulse[1])),
        );
    }

    /// Tries a multi-point normal block solve (`K * delta = residual`, clamped
    /// non-negative accumulated impulses). Returns `None` when the matrix is
    /// ill-conditioned or any accumulated normal impulse would go negative; the
    /// caller then falls back to projected Gauss-Seidel.
    fn try_normal_block(&mut self, constraint: &mut Constraint, count: usize) -> Option<bool> {
        let inv_sum = self.motions[constraint.a].inv_mass + self.motions[constraint.b].inv_mass;
        let mut matrix = [0.0_f64; 16];
        let mut rhs = [0.0_f64; 4];
        for i in 0..count {
            rhs[i] = self.normal_velocity(constraint, i) - constraint.points[i].target_vn;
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
            // Coplanar face manifolds (for example four bottom corners resting
            // on a floor) make the normal block singular: the four normal
            // constraints span only three degrees of freedom. A tiny diagonal
            // shift selects the symmetric minimum-norm impulse instead of
            // falling into an order-dependent Gauss-Seidel asymmetry.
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
                self.apply_normal(constraint, i, delta);
                changed = true;
            }
            constraint.points[i].jn = next[i];
        }
        Some(changed)
    }

    fn solve_normal_pgs(&mut self, constraint: &mut Constraint, count: usize) -> bool {
        let mut changed = false;
        for index in 0..count {
            let residual =
                self.normal_velocity(constraint, index) - constraint.points[index].target_vn;
            let delta = residual / constraint.points[index].k_n;
            let next = (constraint.points[index].jn + delta).max(0.0);
            let apply = next - constraint.points[index].jn;
            if apply != 0.0 {
                self.apply_normal(constraint, index, apply);
                constraint.points[index].jn = next;
                changed = true;
            }
        }
        changed
    }

    fn solve_friction(&mut self, constraint: &mut Constraint, count: usize) -> bool {
        let mut changed = false;
        if constraint.friction <= 0.0 {
            return false;
        }
        for index in 0..count {
            let point = constraint.points[index];
            let slip = self.tangent_velocity(constraint, index);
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
                self.apply_tangent(constraint, index, apply);
                constraint.points[index].jt = clamped;
                changed = true;
            }
        }
        changed
    }

    fn solve_constraint(&mut self, constraint: &mut Constraint) -> bool {
        let count = constraint.count;
        let normal_changed = if count >= 2 {
            match self.try_normal_block(constraint, count) {
                Some(changed) => changed,
                None => self.solve_normal_pgs(constraint, count),
            }
        } else {
            self.solve_normal_pgs(constraint, count)
        };
        let friction_changed = self.solve_friction(constraint, count);
        normal_changed || friction_changed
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
        let zero_gravity = gravity == [0.0, 0.0, 0.0];
        for _ in 0..count {
            let mut changed = false;
            for constraint in constraints {
                let slope = dot(constraint.normal, gravity);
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
        let mut contact_positions: Vec<Vec<[f64; 3]>> = vec![Vec::new(); count];
        for constraint in constraints {
            for index in 0..constraint.count {
                let point = constraint.points[index];
                contact_positions[constraint.a].push(point.position);
                if constraint.b != WORLD {
                    contact_positions[constraint.b].push(point.position);
                }
            }
        }
        let plane_basis = if zero_gravity {
            None
        } else {
            gravity_plane_basis(gravity)
        };
        for (index, (motion, rest)) in self.motions.iter_mut().zip(supported).enumerate().skip(1) {
            let contacts = &contact_positions[index];
            let tolerance = 1e-6 * motion.sleep_radius.max(1.0);
            let balanced = if let Some((e1, e2)) = plane_basis {
                if contacts.is_empty() {
                    false
                } else {
                    let projected: Vec<[f64; 2]> = contacts
                        .iter()
                        .map(|point| [dot(*point, e1), dot(*point, e2)])
                        .collect();
                    let hull = convex_hull_2d(&projected);
                    let center = [dot(motion.center, e1), dot(motion.center, e2)];
                    point_in_convex_hull(&hull, center, tolerance)
                }
            } else {
                contacts.len() >= 2
                    || (contacts.len() == 1 && norm(sub(contacts[0], motion.center)) <= tolerance)
            };
            motion.sleeping = rest
                && balanced
                && sleep_speed_3d(
                    motion.velocity,
                    motion.angular_velocity,
                    motion.sleep_radius,
                ) <= SLEEP_LINEAR_VELOCITY_3D;
            if motion.sleeping {
                motion.velocity = [0.0; 3];
                motion.angular_velocity = [0.0; 3];
            }
        }
    }

    fn earliest_impact(&self, remaining: f64) -> Option<f64> {
        let mut earliest: Option<f64> = None;
        for (a, b) in self.broadphase(remaining, self.tolerance_margin) {
            let shape_a = self.world_shape(a);
            let shape_b = self.world_shape(b);
            let gap = pair_gap(shape_a, shape_b);
            let band = near_contact_band(self.parts[a].shape, self.parts[b].shape);
            if gap <= band {
                continue;
            }
            let (_, velocity_a, omega_a, _, _) = self.part_kinematics(a);
            let (_, velocity_b, omega_b, _, _) = self.part_kinematics(b);
            if let Some(time) = pair_sweep_time(
                shape_a, velocity_a, omega_a, shape_b, velocity_b, omega_b, gap, remaining,
            ) && time > 0.0
                && time <= remaining
                && earliest.is_none_or(|current| time < current)
            {
                earliest = Some(time);
            }
        }
        earliest
    }

    /// Upper bound on the time the current near-contact pairs (SAT gap within
    /// [`near_contact_band`]) may advance without the next pass seeing a
    /// penetration deeper than the thinner participant's smallest half extent.
    /// Pairs that are separating or opening under rotation return the full
    /// `remaining` time.
    fn contact_advance_limit(&self, remaining: f64) -> f64 {
        let mut limit = remaining;
        for (a, b) in self.broadphase(0.0, self.tolerance_margin) {
            let shape_a = self.parts[a].shape;
            let shape_b = self.parts[b].shape;
            let allowance = near_contact_band(shape_a, shape_b);
            let world_a = self.world_shape(a);
            let world_b = self.world_shape(b);
            if pair_gap(world_a, world_b) > allowance {
                continue;
            }
            let (_, velocity_a, omega_a, _, half_a) = self.part_kinematics(a);
            let (_, velocity_b, omega_b, _, half_b) = self.part_kinematics(b);
            let closing = match (world_a, world_b) {
                (WorldShape3::Obb(obb_a), WorldShape3::Obb(obb_b)) => {
                    let relative_velocity = sub(velocity_a, velocity_b);
                    let delta = sub(obb_b.center, obb_a.center);
                    let rotation_rate = rotation_rate_bound_3d(half_a.rotation_half(), omega_a)
                        + rotation_rate_bound_3d(half_b.rotation_half(), omega_b);
                    let a_axes = obb_a.axes();
                    let b_axes = obb_b.axes();
                    let mut closing = 0.0_f64;
                    for axis in super::geometry::candidate_axes_3d(&a_axes, &b_axes) {
                        let offset = dot(delta, axis);
                        let speed = dot(relative_velocity, axis);
                        let sign = if offset >= 0.0 { 1.0 } else { -1.0 };
                        let linear = (sign * speed).max(0.0);
                        closing = closing.max(linear + rotation_rate);
                    }
                    closing
                }
                _ => {
                    mixed_closing_bound(shape_a, velocity_a, omega_a, shape_b, velocity_b, omega_b)
                }
            };
            if closing <= 0.0 || !closing.is_finite() {
                continue;
            }
            if allowance > 0.0 {
                limit = limit.min(allowance / closing);
            }
        }
        limit
    }

    fn run(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        continuous: bool,
    ) -> Result<(), Oriented3dError> {
        if !continuous {
            self.advance(dt)?;
            self.project_positions(iterations);
            let mut constraints = self.collect_contacts()?;
            self.solve_contacts(&mut constraints, iterations);
            self.settle(&constraints, gravity);
            return Ok(());
        }
        let mut remaining = dt;
        for _ in 0..MAX_IMPACTS_3D {
            self.project_positions(iterations);
            let mut constraints = self.collect_contacts()?;
            self.solve_contacts(&mut constraints, iterations);
            if remaining <= 0.0 {
                self.settle(&constraints, gravity);
                return Ok(());
            }
            let contact_limit = self.contact_advance_limit(remaining);
            let impact = self.earliest_impact(remaining);
            let advance = match impact {
                Some(time) if time > 0.0 && time < contact_limit => time,
                _ => contact_limit,
            };
            if advance <= 0.0 || !advance.is_finite() {
                return Err(Oriented3dError::Capacity);
            }
            let advance = advance.min(remaining);
            self.advance(advance)?;
            remaining -= advance;
        }
        Err(Oriented3dError::Capacity)
    }

    fn publish(
        &self,
        bodies: &mut OrientedBodies3D<'_>,
        capsules: &mut [OrientedCapsuleBody3D],
    ) -> Result<(), Oriented3dError> {
        if self.motions[1..].iter().any(|motion| !motion.valid()) {
            return Err(Oriented3dError::InvalidBody);
        }
        let (box_motions, rest) = self.motions[1..].split_at(self.box_count);
        let (sphere_motions, capsule_motions) = rest.split_at(self.sphere_count);
        if box_motions.len() != bodies.boxes.len()
            || sphere_motions.len() != bodies.spheres.len()
            || capsule_motions.len() != capsules.len()
        {
            return Err(Oriented3dError::InvalidBody);
        }
        for (body, motion) in bodies.boxes.iter_mut().zip(box_motions) {
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.orientation = motion.orientation;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
        }
        for (body, motion) in bodies.spheres.iter_mut().zip(sphere_motions) {
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.orientation = motion.orientation;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
        }
        for (body, motion) in capsules.iter_mut().zip(capsule_motions) {
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.orientation = motion.orientation;
            body.axis = quaternion_axis(motion.orientation);
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
        }
        Ok(())
    }
}

fn static_sphere_valid(fixed: &StaticSphere3D) -> bool {
    fixed.center.iter().all(|value| value.is_finite())
        && fixed.radius.is_finite()
        && fixed.radius > 0.0
        && fixed.restitution.is_finite()
        && (0.0..=1.0).contains(&fixed.restitution)
        && fixed.friction.is_finite()
        && fixed.friction >= 0.0
}

#[allow(clippy::too_many_arguments)]
pub(super) fn step_world(
    bodies: &mut OrientedBodies3D<'_>,
    capsules: &mut [OrientedCapsuleBody3D],
    statics: &OrientedStatics3D<'_>,
    static_capsules: &[StaticOrientedCapsule3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), Oriented3dError> {
    let dynamic_count = bodies.boxes.len() + bodies.spheres.len() + capsules.len();
    let static_count = statics.boxes.len() + statics.spheres.len() + static_capsules.len();
    if dynamic_count > MAX_BODIES_3D || static_count > MAX_BODIES_3D {
        return Err(Oriented3dError::Capacity);
    }
    if bodies.boxes.iter().any(|body| !body.valid())
        || bodies.spheres.iter().any(|body| !body.valid())
        || capsules.iter().any(|body| !body.valid())
        || statics.boxes.iter().any(|fixed| !fixed.valid())
        || statics
            .spheres
            .iter()
            .any(|fixed| !static_sphere_valid(fixed))
        || static_capsules.iter().any(|fixed| !fixed.valid())
    {
        return Err(Oriented3dError::InvalidBody);
    }
    let mut world = World3::build(bodies, capsules, statics, static_capsules)?;
    world.prepare(gravity, dt, iterations)?;
    world.run(gravity, dt, iterations, continuous)?;
    world.publish(bodies, capsules)
}

/// Advances oriented 3D boxes with angular dynamics, SAT contacts, friction,
/// restitution, position correction, sleeping and optional conservative CCD.
///
/// `continuous = false` integrates the whole tick and resolves the contacts
/// found at the end pose. `continuous = true` advances to each earliest impact,
/// resolves it and continues with the remaining time. Inputs are validated
/// before any body is modified; an error leaves the input slice unchanged.
///
/// # Errors
/// Returns [`Oriented3dError::Capacity`] when the body/static/contact/impact
/// budget is exceeded, [`Oriented3dError::InvalidBody`] for malformed bodies,
/// statics or non-finite motion, and [`Oriented3dError::InvalidConfig`] for a
/// bad timestep, gravity or iteration count.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_3d(
    bodies: &mut [ObbBody3D],
    statics: &[StaticObb3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), Oriented3dError> {
    let mut scene_bodies = OrientedBodies3D {
        boxes: bodies,
        spheres: &mut [],
    };
    let scene_statics = OrientedStatics3D {
        boxes: statics,
        spheres: &[],
    };
    step_world(
        &mut scene_bodies,
        &mut [],
        &scene_statics,
        &[],
        gravity,
        dt,
        iterations,
        continuous,
    )
}

/// Advances an oriented box/sphere scene: dynamic boxes in `bodies.boxes`,
/// dynamic spheres in `bodies.spheres`, static boxes in `statics.boxes` and
/// static spheres in `statics.spheres`. Boxes and spheres share one contact
/// solve (box-box SAT manifolds, sphere-box and sphere-sphere contacts), one
/// sleep pass and one continuous-advance timeline.
///
/// `continuous = false` integrates the whole tick and resolves the contacts
/// found at the end pose. `continuous = true` advances to each earliest impact
/// (exact SAT sweep for box pairs, conservative closing bound for sphere
/// pairs), resolves it and continues with the remaining time. Inputs are
/// validated before any body is modified; an error leaves the input unchanged.
///
/// # Errors
/// Returns [`Oriented3dError::Capacity`] when the dynamic/static/contact/impact
/// budget is exceeded, [`Oriented3dError::InvalidBody`] for malformed bodies,
/// statics or non-finite motion, and [`Oriented3dError::InvalidConfig`] for a
/// bad timestep, gravity or iteration count.
pub fn step_oriented_scene_3d(
    bodies: &mut OrientedBodies3D<'_>,
    statics: &OrientedStatics3D<'_>,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), Oriented3dError> {
    step_world(
        bodies,
        &mut [],
        statics,
        &[],
        gravity,
        dt,
        iterations,
        continuous,
    )
}

/// Continuous oriented box/sphere scene step; see [`step_oriented_scene_3d`].
///
/// # Errors
/// Same validation and capacity errors as [`step_oriented_scene_3d`].
pub fn step_oriented_scene_3d_ccd(
    bodies: &mut OrientedBodies3D<'_>,
    statics: &OrientedStatics3D<'_>,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Oriented3dError> {
    step_world(bodies, &mut [], statics, &[], gravity, dt, iterations, true)
}

/// Discrete step: integrates the whole tick, then resolves SAT contacts.
///
/// # Errors
/// Same validation and capacity errors as [`step_oriented_3d`].
pub fn step_oriented_bodies_3d(
    bodies: &mut [ObbBody3D],
    statics: &[StaticObb3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Oriented3dError> {
    step_oriented_3d(bodies, statics, gravity, dt, iterations, false)
}

/// Continuous step: advances to each earliest impact with conservative swept
/// CCD, resolves it and continues with the remaining time.
///
/// # Errors
/// Same validation and capacity errors as [`step_oriented_3d`].
pub fn step_oriented_bodies_3d_ccd(
    bodies: &mut [ObbBody3D],
    statics: &[StaticObb3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), Oriented3dError> {
    step_oriented_3d(bodies, statics, gravity, dt, iterations, true)
}
