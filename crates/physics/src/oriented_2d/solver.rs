//! Oriented 2D stepping loop: sequential impulse contacts, position correction,
//! sleeping and continuous collision advancement.
use super::geometry::{
    Obb2, pair_tolerance_2d, rotation_closing_bound, sat_best_axis, sat_manifold_with_tolerance,
    swept_entry,
};
use super::{
    CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR, MAX_CONTACTS_2D, MAX_IMPACTS_2D,
    RESTITUTION_VELOCITY_THRESHOLD, SLEEP_LINEAR_VELOCITY_2D, box_inertia_2d, cross2, dot2,
    finite2, rotation_axes, sleep_speed_2d, wrap_angle,
};
use crate::rigid_2d::{Body2D, MAX_BODIES_2D, Rigid2dError, StaticBox2D};

const WORLD: usize = 0;

/// Solver contact tolerance: size-relative base tolerance plus the contact
/// skin of the thinner participant.
fn pair_contact_tolerance(a: Obb2, b: Obb2) -> f64 {
    let min_extent = a
        .half_extents
        .iter()
        .chain(b.half_extents.iter())
        .fold(f64::INFINITY, |best, value| best.min(*value));
    pair_tolerance_2d(a, b).max(CONTACT_SKIN_FACTOR * min_extent)
}

#[derive(Clone, Copy, Debug)]
struct Motion2 {
    center: [f64; 2],
    velocity: [f64; 2],
    angle: f64,
    angular_velocity: f64,
    inv_mass: f64,
    inv_inertia: f64,
    sleep_radius: f64,
    sleeping: bool,
}

impl Default for Motion2 {
    fn default() -> Self {
        Self {
            center: [0.0; 2],
            velocity: [0.0; 2],
            angle: 0.0,
            angular_velocity: 0.0,
            inv_mass: 0.0,
            inv_inertia: 0.0,
            sleep_radius: 0.0,
            sleeping: false,
        }
    }
}

impl Motion2 {
    fn point_velocity(self, arm: [f64; 2]) -> [f64; 2] {
        [
            self.velocity[0] - self.angular_velocity * arm[1],
            self.velocity[1] + self.angular_velocity * arm[0],
        ]
    }
}

#[derive(Clone, Copy, Debug)]
struct Part2 {
    /// Index into `World2::motions`; `0` is the fixed world.
    owner: usize,
    /// Static world centre; dynamic parts use their motion centre.
    center: [f64; 2],
    half_extents: [f64; 2],
    /// Static world angle; dynamic parts use their motion angle.
    angle: f64,
    restitution: f64,
    friction: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct PointState {
    r_a: [f64; 2],
    r_b: [f64; 2],
    a_cross_n: f64,
    b_cross_n: f64,
    a_cross_t: f64,
    b_cross_t: f64,
    k_n: f64,
    k_t: f64,
    target_vn: f64,
    jn: f64,
    jt: f64,
}

#[derive(Clone, Copy, Debug)]
struct Constraint {
    a: usize,
    b: usize,
    normal: [f64; 2],
    tangent: [f64; 2],
    friction: f64,
    points: [PointState; 2],
    count: usize,
    k_off: f64,
}

struct World2 {
    motions: Vec<Motion2>,
    parts: Vec<Part2>,
    tolerance_margin: f64,
}

impl World2 {
    fn build(bodies: &[Body2D], statics: &[StaticBox2D]) -> Result<Self, Rigid2dError> {
        let mut motions = Vec::with_capacity(bodies.len() + 1);
        motions.push(Motion2::default());
        let mut parts = Vec::with_capacity(bodies.len() + statics.len());
        let mut extent = 0.0_f64;
        for body in bodies {
            let inv_mass = body.mass.recip();
            let inertia = box_inertia_2d(body.mass, body.half_extents);
            let inv_inertia = inertia.recip();
            if !inv_mass.is_finite()
                || inv_mass <= 0.0
                || !inv_inertia.is_finite()
                || inv_inertia <= 0.0
            {
                return Err(Rigid2dError::InvalidBody);
            }
            let owner = motions.len();
            motions.push(Motion2 {
                center: body.center,
                velocity: body.velocity,
                angle: body.angle,
                angular_velocity: body.angular_velocity,
                inv_mass,
                inv_inertia,
                sleep_radius: body.half_extents[0].max(body.half_extents[1]),
                sleeping: body.sleeping,
            });
            parts.push(Part2 {
                owner,
                center: [0.0; 2],
                half_extents: body.half_extents,
                angle: 0.0,
                restitution: body.restitution,
                friction: body.friction,
            });
            extent = extent.max(body.half_extents[0]).max(body.half_extents[1]);
        }
        for fixed in statics {
            parts.push(Part2 {
                owner: WORLD,
                center: fixed.center,
                half_extents: fixed.half_extents,
                angle: fixed.angle,
                restitution: fixed.restitution,
                friction: fixed.friction,
            });
            extent = extent.max(fixed.half_extents[0]).max(fixed.half_extents[1]);
        }
        Ok(Self {
            motions,
            parts,
            // The broad phase must include every pair inside the largest
            // possible contact tolerance (base tolerance or contact skin).
            tolerance_margin: (CONTACT_TOLERANCE_FACTOR + CONTACT_SKIN_FACTOR) * extent,
        })
    }

    fn world_obb(&self, part: usize) -> Obb2 {
        let reference = self.parts[part];
        if reference.owner == WORLD {
            Obb2::new(reference.center, reference.half_extents, reference.angle)
        } else {
            let motion = self.motions[reference.owner];
            Obb2::new(motion.center, reference.half_extents, motion.angle)
        }
    }

    /// `(center, velocity, angular_velocity, angle, half_extents)` for a part.
    fn part_kinematics(&self, part: usize) -> ([f64; 2], [f64; 2], f64, f64, [f64; 2]) {
        let reference = self.parts[part];
        if reference.owner == WORLD {
            (
                reference.center,
                [0.0; 2],
                0.0,
                reference.angle,
                reference.half_extents,
            )
        } else {
            let motion = self.motions[reference.owner];
            (
                motion.center,
                motion.velocity,
                motion.angular_velocity,
                motion.angle,
                reference.half_extents,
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
        for index in 0..count {
            let (center, velocity, angular_velocity, angle, half) = self.part_kinematics(index);
            let (ux, uy) = rotation_axes(angle);
            let extent_x = half[0] * ux[0].abs() + half[1] * uy[0].abs();
            let extent_y = half[0] * ux[1].abs() + half[1] * uy[1].abs();
            let (sweep_x, sweep_y) = if sweep_time > 0.0 {
                let rate_radius = half[0].max(half[1]);
                let rotation = angular_velocity.abs() * rate_radius * sweep_time;
                (
                    velocity[0].abs() * sweep_time + rotation,
                    velocity[1].abs() * sweep_time + rotation,
                )
            } else {
                (0.0, 0.0)
            };
            min_x[index] = center[0] - extent_x - sweep_x - margin;
            max_x[index] = center[0] + extent_x + sweep_x + margin;
            min_y[index] = center[1] - extent_y - sweep_y - margin;
            max_y[index] = center[1] + extent_y + sweep_y + margin;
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
        gravity: [f64; 2],
        dt: f64,
        iterations: usize,
    ) -> Result<(), Rigid2dError> {
        if !finite2(gravity)
            || !dt.is_finite()
            || dt <= 0.0
            || dt > 1.0
            || !(1..=64).contains(&iterations)
        {
            return Err(Rigid2dError::InvalidConfig);
        }
        for motion in &mut self.motions[1..] {
            let speed = sleep_speed_2d(
                motion.velocity,
                motion.angular_velocity,
                motion.sleep_radius,
            );
            if motion.sleeping && speed <= SLEEP_LINEAR_VELOCITY_2D {
                motion.velocity = [0.0; 2];
                motion.angular_velocity = 0.0;
            } else {
                motion.velocity[0] += gravity[0] * dt;
                motion.velocity[1] += gravity[1] * dt;
            }
            if !finite2(motion.center)
                || !finite2(motion.velocity)
                || !motion.angle.is_finite()
                || !motion.angular_velocity.is_finite()
            {
                return Err(Rigid2dError::InvalidBody);
            }
        }
        Ok(())
    }

    fn advance(&mut self, time: f64) -> Result<(), Rigid2dError> {
        for motion in &mut self.motions[1..] {
            motion.center[0] += motion.velocity[0] * time;
            motion.center[1] += motion.velocity[1] * time;
            if motion.angular_velocity != 0.0 && time != 0.0 {
                motion.angle = wrap_angle(motion.angle + motion.angular_velocity * time);
            }
            if !finite2(motion.center)
                || !finite2(motion.velocity)
                || !motion.angle.is_finite()
                || !motion.angular_velocity.is_finite()
            {
                return Err(Rigid2dError::InvalidBody);
            }
        }
        Ok(())
    }

    fn project_positions(&mut self, iterations: usize) {
        for _ in 0..iterations {
            let pairs = self.contact_pairs();
            let mut corrected = false;
            for (a, b) in pairs {
                let obb_a = self.world_obb(a);
                let obb_b = self.world_obb(b);
                let tolerance = pair_contact_tolerance(obb_a, obb_b);
                let Some(manifold) = sat_manifold_with_tolerance(obb_a, obb_b, tolerance) else {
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
                    corrected = true;
                }
                if inv_b > 0.0 {
                    let motion = &mut self.motions[owner_b];
                    motion.center[0] += normal[0] * scale * inv_b;
                    motion.center[1] += normal[1] * scale * inv_b;
                    corrected = true;
                }
            }
            if !corrected {
                break;
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn collect_contacts(&self) -> Result<Vec<Constraint>, Rigid2dError> {
        let mut constraints = Vec::new();
        for (a, b) in self.contact_pairs() {
            let obb_a = self.world_obb(a);
            let obb_b = self.world_obb(b);
            let tolerance = pair_contact_tolerance(obb_a, obb_b);
            let Some(manifold) = sat_manifold_with_tolerance(obb_a, obb_b, tolerance) else {
                continue;
            };
            let owner_a = self.parts[a].owner;
            let owner_b = self.parts[b].owner;
            let material = |part: usize| (self.parts[part].restitution, self.parts[part].friction);
            let (restitution_a, friction_a) = material(a);
            let (restitution_b, friction_b) = material(b);
            // Restitution uses the more elastic material so an authored body
            // restitution is visible against default static geometry. A fixed
            // surface prescribes tangential friction, matching the legacy 2D
            // solver so an explicitly frictionless floor stays frictionless.
            let restitution = restitution_a.max(restitution_b);
            let friction = if owner_b == WORLD {
                friction_b
            } else if owner_a == WORLD {
                friction_a
            } else {
                friction_a.max(friction_b)
            };
            if constraints.len() >= MAX_CONTACTS_2D {
                return Err(Rigid2dError::Capacity);
            }
            let motion_a = self.motions[owner_a];
            let motion_b = self.motions[owner_b];
            let normal = manifold.normal;
            let tangent = [-normal[1], normal[0]];
            let mut points = [PointState::default(); 2];
            let mut count = 0usize;
            for index in 0..manifold.count {
                let contact = manifold.points[index];
                if !finite2(contact.position) || !contact.penetration.is_finite() {
                    return Err(Rigid2dError::InvalidBody);
                }
                let arm_a = [
                    contact.position[0] - motion_a.center[0],
                    contact.position[1] - motion_a.center[1],
                ];
                let arm_b = if owner_b == WORLD {
                    [0.0; 2]
                } else {
                    [
                        contact.position[0] - motion_b.center[0],
                        contact.position[1] - motion_b.center[1],
                    ]
                };
                let a_cross_n = cross2(arm_a, normal);
                let b_cross_n = cross2(arm_b, normal);
                let k_n = motion_a.inv_mass
                    + motion_b.inv_mass
                    + motion_a.inv_inertia * a_cross_n * a_cross_n
                    + motion_b.inv_inertia * b_cross_n * b_cross_n;
                let a_cross_t = cross2(arm_a, tangent);
                let b_cross_t = cross2(arm_b, tangent);
                let k_t = motion_a.inv_mass
                    + motion_b.inv_mass
                    + motion_a.inv_inertia * a_cross_t * a_cross_t
                    + motion_b.inv_inertia * b_cross_t * b_cross_t;
                if !k_n.is_finite() || k_n <= 0.0 || !k_t.is_finite() || k_t <= 0.0 {
                    return Err(Rigid2dError::InvalidBody);
                }
                let velocity_a = motion_a.point_velocity(arm_a);
                let velocity_b = motion_b.point_velocity(arm_b);
                let relative = [velocity_a[0] - velocity_b[0], velocity_a[1] - velocity_b[1]];
                let normal_speed = dot2(relative, normal);
                let target_vn = if normal_speed > RESTITUTION_VELOCITY_THRESHOLD {
                    -restitution * normal_speed
                } else {
                    0.0
                };
                points[count] = PointState {
                    r_a: arm_a,
                    r_b: arm_b,
                    a_cross_n,
                    b_cross_n,
                    a_cross_t,
                    b_cross_t,
                    k_n,
                    k_t,
                    target_vn,
                    jn: 0.0,
                    jt: 0.0,
                };
                count += 1;
            }
            if count == 0 {
                continue;
            }
            let k_off = if count == 2 {
                motion_a.inv_mass
                    + motion_b.inv_mass
                    + motion_a.inv_inertia * points[0].a_cross_n * points[1].a_cross_n
                    + motion_b.inv_inertia * points[0].b_cross_n * points[1].b_cross_n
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

    fn normal_velocity(&self, constraint: &Constraint, index: usize) -> f64 {
        let point = constraint.points[index];
        let velocity_a = self.motions[constraint.a].point_velocity(point.r_a);
        let velocity_b = self.motions[constraint.b].point_velocity(point.r_b);
        dot2(
            [velocity_a[0] - velocity_b[0], velocity_a[1] - velocity_b[1]],
            constraint.normal,
        )
    }

    fn tangent_velocity(&self, constraint: &Constraint, index: usize) -> f64 {
        let point = constraint.points[index];
        let velocity_a = self.motions[constraint.a].point_velocity(point.r_a);
        let velocity_b = self.motions[constraint.b].point_velocity(point.r_b);
        dot2(
            [velocity_a[0] - velocity_b[0], velocity_a[1] - velocity_b[1]],
            constraint.tangent,
        )
    }

    fn apply_normal(&mut self, constraint: &Constraint, index: usize, impulse: f64) {
        let point = constraint.points[index];
        let normal = constraint.normal;
        let motion_a = &mut self.motions[constraint.a];
        motion_a.velocity[0] -= impulse * normal[0] * motion_a.inv_mass;
        motion_a.velocity[1] -= impulse * normal[1] * motion_a.inv_mass;
        motion_a.angular_velocity -= impulse * motion_a.inv_inertia * point.a_cross_n;
        let motion_b = &mut self.motions[constraint.b];
        motion_b.velocity[0] += impulse * normal[0] * motion_b.inv_mass;
        motion_b.velocity[1] += impulse * normal[1] * motion_b.inv_mass;
        motion_b.angular_velocity += impulse * motion_b.inv_inertia * point.b_cross_n;
    }

    fn apply_tangent(&mut self, constraint: &Constraint, index: usize, impulse: f64) {
        let point = constraint.points[index];
        let tangent = constraint.tangent;
        let motion_a = &mut self.motions[constraint.a];
        motion_a.velocity[0] -= impulse * tangent[0] * motion_a.inv_mass;
        motion_a.velocity[1] -= impulse * tangent[1] * motion_a.inv_mass;
        motion_a.angular_velocity -= impulse * motion_a.inv_inertia * point.a_cross_t;
        let motion_b = &mut self.motions[constraint.b];
        motion_b.velocity[0] += impulse * tangent[0] * motion_b.inv_mass;
        motion_b.velocity[1] += impulse * tangent[1] * motion_b.inv_mass;
        motion_b.angular_velocity += impulse * motion_b.inv_inertia * point.b_cross_t;
    }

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
                let slip = self.tangent_velocity(constraint, index);
                let delta = slip / constraint.points[index].k_t;
                let limit = constraint.friction * constraint.points[index].jn;
                let next = (constraint.points[index].jt + delta).clamp(-limit, limit);
                let apply = next - constraint.points[index].jt;
                if apply != 0.0 {
                    self.apply_tangent(constraint, index, apply);
                    constraint.points[index].jt = next;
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

    fn settle(&mut self, constraints: &[Constraint], gravity: [f64; 2]) {
        let count = self.motions.len();
        if constraints.is_empty() {
            for motion in &mut self.motions[1..] {
                motion.sleeping = false;
            }
            return;
        }
        let mut supported = vec![false; count];
        supported[WORLD] = true;
        let zero_gravity = gravity == [0.0, 0.0];
        for _ in 0..count {
            let mut changed = false;
            for constraint in constraints {
                let slope = dot2(constraint.normal, gravity);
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
        // A single corner contact has an unbalanced gravity torque and must
        // keep rotating until a second contact (or a normal through the
        // centre) balances it; otherwise a near-flat box could sleep tilted.
        let mut contact_points = vec![0usize; count];
        let mut single_arm = vec![0.0_f64; count];
        for constraint in constraints {
            for index in 0..constraint.count {
                let point = constraint.points[index];
                contact_points[constraint.a] += 1;
                single_arm[constraint.a] =
                    single_arm[constraint.a].max(cross2(point.r_a, constraint.normal).abs());
                if constraint.b != WORLD {
                    contact_points[constraint.b] += 1;
                    single_arm[constraint.b] =
                        single_arm[constraint.b].max(cross2(point.r_b, constraint.normal).abs());
                }
            }
        }
        for (index, (motion, rest)) in self.motions.iter_mut().zip(supported).enumerate().skip(1) {
            let balanced = contact_points[index] >= 2
                || (contact_points[index] == 1
                    && single_arm[index] <= 1e-6 * motion.sleep_radius.max(1.0));
            motion.sleeping = rest
                && balanced
                && sleep_speed_2d(
                    motion.velocity,
                    motion.angular_velocity,
                    motion.sleep_radius,
                ) <= SLEEP_LINEAR_VELOCITY_2D;
            if motion.sleeping {
                motion.velocity = [0.0; 2];
                motion.angular_velocity = 0.0;
            }
        }
    }

    fn earliest_impact(&self, remaining: f64) -> Option<f64> {
        let mut earliest: Option<f64> = None;
        for (a, b) in self.broadphase(remaining, self.tolerance_margin) {
            let obb_a = self.world_obb(a);
            let obb_b = self.world_obb(b);
            let tolerance = pair_contact_tolerance(obb_a, obb_b);
            if sat_best_axis(obb_a, obb_b).gap() <= tolerance {
                continue;
            }
            let (_, velocity_a, omega_a, _, _) = self.part_kinematics(a);
            let (_, velocity_b, omega_b, _, _) = self.part_kinematics(b);
            if let Some((time, _)) = swept_entry(
                obb_a, velocity_a, omega_a, obb_b, velocity_b, omega_b, remaining,
            ) && time > 0.0
                && time <= remaining
                && earliest.is_none_or(|current| time < current)
            {
                earliest = Some(time);
            }
        }
        earliest
    }

    /// Upper bound on the time the current in-contact pairs may advance
    /// without the next pass seeing a penetration deeper than the thinner
    /// participant. Pairs that are separating or opening under rotation return
    /// the full `remaining` time.
    fn contact_advance_limit(&self, remaining: f64) -> f64 {
        let mut limit = remaining;
        for (a, b) in self.broadphase(0.0, self.tolerance_margin) {
            let obb_a = self.world_obb(a);
            let obb_b = self.world_obb(b);
            let tolerance = pair_contact_tolerance(obb_a, obb_b);
            if sat_best_axis(obb_a, obb_b).gap() > tolerance {
                continue;
            }
            let (_, velocity_a, omega_a, _, half_a) = self.part_kinematics(a);
            let (_, velocity_b, omega_b, _, half_b) = self.part_kinematics(b);
            let relative_velocity = [velocity_a[0] - velocity_b[0], velocity_a[1] - velocity_b[1]];
            let delta = [
                obb_b.center[0] - obb_a.center[0],
                obb_b.center[1] - obb_a.center[1],
            ];
            let mut closing = 0.0_f64;
            for axis in [
                obb_a.axes().0,
                obb_a.axes().1,
                obb_b.axes().0,
                obb_b.axes().1,
            ] {
                let offset = dot2(delta, axis);
                let speed = dot2(relative_velocity, axis);
                let sign = if offset >= 0.0 { 1.0 } else { -1.0 };
                let linear = (sign * speed).max(0.0);
                let rotational =
                    rotation_closing_bound(half_a, obb_a.angle, omega_a, axis, remaining)
                        + rotation_closing_bound(half_b, obb_b.angle, omega_b, axis, remaining);
                closing = closing.max(linear + rotational);
            }
            if closing <= 0.0 || !closing.is_finite() {
                continue;
            }
            let allowance = half_a[0].min(half_a[1]).min(half_b[0]).min(half_b[1]);
            if allowance > 0.0 {
                limit = limit.min(allowance / closing);
            }
        }
        limit
    }

    fn run(
        &mut self,
        gravity: [f64; 2],
        dt: f64,
        iterations: usize,
        continuous: bool,
    ) -> Result<(), Rigid2dError> {
        if !continuous {
            self.advance(dt)?;
            self.project_positions(iterations);
            let mut constraints = self.collect_contacts()?;
            self.solve_contacts(&mut constraints, iterations);
            self.settle(&constraints, gravity);
            return Ok(());
        }
        let mut remaining = dt;
        for _ in 0..MAX_IMPACTS_2D {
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
                return Err(Rigid2dError::Capacity);
            }
            let advance = advance.min(remaining);
            self.advance(advance)?;
            remaining -= advance;
        }
        Err(Rigid2dError::Capacity)
    }

    fn publish(&self, bodies: &mut [Body2D]) -> Result<(), Rigid2dError> {
        for (body, motion) in bodies.iter_mut().zip(&self.motions[1..]) {
            if !finite2(motion.center)
                || !finite2(motion.velocity)
                || !motion.angle.is_finite()
                || !motion.angular_velocity.is_finite()
            {
                return Err(Rigid2dError::InvalidBody);
            }
            body.center = motion.center;
            body.velocity = motion.velocity;
            body.angle = motion.angle;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
        }
        Ok(())
    }
}

/// Advances 2D boxes with angular dynamics, SAT contacts and optional CCD.
///
/// `continuous = false` integrates the whole tick and resolves the contacts
/// found at the end pose. `continuous = true` advances to each earliest impact,
/// resolves it and continues with the remaining time. Inputs are validated
/// before any body is modified; an error leaves the input slice unchanged.
///
/// # Errors
/// Returns [`Rigid2dError::Capacity`] when the body/static/contact/impact budget
/// is exceeded, [`Rigid2dError::InvalidBody`] for malformed bodies or non-finite
/// motion, and [`Rigid2dError::InvalidConfig`] for a bad timestep, gravity or
/// iteration count.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_2d(
    bodies: &mut [Body2D],
    statics: &[StaticBox2D],
    gravity: [f64; 2],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), Rigid2dError> {
    if bodies.len() > MAX_BODIES_2D || statics.len() > MAX_BODIES_2D {
        return Err(Rigid2dError::Capacity);
    }
    if bodies.iter().any(|body| !body.valid()) || statics.iter().any(|fixed| !fixed.valid()) {
        return Err(Rigid2dError::InvalidBody);
    }
    let mut world = World2::build(bodies, statics)?;
    world.prepare(gravity, dt, iterations)?;
    world.run(gravity, dt, iterations, continuous)?;
    world.publish(bodies)
}
