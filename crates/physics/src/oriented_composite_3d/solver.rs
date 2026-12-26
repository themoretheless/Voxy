//! Oriented composite stepping loop: sequential-impulse contacts with full 3x3
//! world inverse inertia, friction, restitution, position correction,
//! support-graph sleeping and conservative continuous collision advancement.
//! World construction lives in `world`; the public scene step entry points are
//! re-exported from this module.
use super::contacts::part_pair_manifold;
use super::part::{CompositeWorldShape, part_pair_band, part_pair_tolerance};
use super::sweep::{pair_closing_bound, pair_sweep_lower_bound, shape_pair_gap};
use super::world::{CompositeBodies3D, CompositeStatics3D, Motion3, WORLD, World};
use super::{
    MAX_CONTACTS_3D, MAX_IMPACTS_3D, MAX_ITERATIONS, OrientedComposite3dError,
    RESTITUTION_VELOCITY_THRESHOLD, SLEEP_LINEAR_VELOCITY_3D, sleep_speed_3d,
};
use crate::math::{add, cholesky_solve_in_place, cross, dot, finite3, norm, scale, sub};
use crate::oriented_3d::{advance_orientation, quat_rotate};
use crate::oriented_triangle_3d::{
    MAX_BROADPHASE_CANDIDATES_3D, TriangleMesh3D, shape_bounding_radius, shape_mesh_nearest,
    shape_triangle_contact_with_tolerance, shape_triangle_gap, shape_triangle_proximity,
    swept_lower_bound, triangle_contact_band, triangle_contact_tolerance,
};

#[derive(Clone, Copy, Debug)]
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

impl Default for PointState {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            r_a: [0.0; 3],
            r_b: [0.0; 3],
            a_cross_n: [0.0; 3],
            b_cross_n: [0.0; 3],
            a_n: [0.0; 3],
            b_n: [0.0; 3],
            a_t1: [0.0; 3],
            b_t1: [0.0; 3],
            a_t2: [0.0; 3],
            b_t2: [0.0; 3],
            k_n: 0.0,
            k_t11: 0.0,
            k_t12: 0.0,
            k_t22: 0.0,
            target_vn: 0.0,
            jn: 0.0,
            jt: [0.0; 2],
        }
    }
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

impl World {
    fn prepare(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), OrientedComposite3dError> {
        if !finite3(gravity)
            || !dt.is_finite()
            || dt <= 0.0
            || dt > 1.0
            || !(1..=MAX_ITERATIONS).contains(&iterations)
        {
            return Err(OrientedComposite3dError::InvalidConfig);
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
            if !motion.valid(true) {
                return Err(OrientedComposite3dError::InvalidBody);
            }
        }
        Ok(())
    }

    fn advance(&mut self, time: f64) -> Result<(), OrientedComposite3dError> {
        for motion in &mut self.motions[1..] {
            motion.com[0] += motion.velocity[0] * time;
            motion.com[1] += motion.velocity[1] * time;
            motion.com[2] += motion.velocity[2] * time;
            if motion.angular_velocity != [0.0, 0.0, 0.0] && time != 0.0 {
                motion.orientation =
                    advance_orientation(motion.orientation, motion.angular_velocity, time)
                        .ok_or(OrientedComposite3dError::InvalidBody)?;
            }
            motion.center = sub(
                motion.com,
                quat_rotate(motion.orientation, motion.com_local),
            );
            if !motion.valid(true) {
                return Err(OrientedComposite3dError::InvalidBody);
            }
        }
        Ok(())
    }

    /// Linear position correction along the contact normal (penetration split
    /// by inverse mass). Both the body origin and the centre of mass move by
    /// the same delta.
    fn project_positions(
        &mut self,
        iterations: usize,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<(), OrientedComposite3dError> {
        for _ in 0..iterations {
            let pairs = self.contact_pairs();
            let mut corrected = false;
            for (a, b) in pairs {
                let shape_a = self.world_shape(a);
                let shape_b = self.world_shape(b);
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
                let owner_a = self.parts[a].owner;
                let owner_b = self.parts[b].owner;
                let inv_a = self.motions[owner_a].inv_mass;
                let inv_b = self.motions[owner_b].inv_mass;
                let total = inv_a + inv_b;
                if total <= 0.0 || !total.is_finite() {
                    continue;
                }
                let scale_value = penetration / total;
                let normal = manifold.normal;
                if inv_a > 0.0 {
                    let shift = scale(normal, scale_value * inv_a);
                    let motion = &mut self.motions[owner_a];
                    motion.com = sub(motion.com, shift);
                    motion.center = sub(motion.center, shift);
                    corrected = true;
                }
                if inv_b > 0.0 {
                    let shift = scale(normal, scale_value * inv_b);
                    let motion = &mut self.motions[owner_b];
                    motion.com = add(motion.com, shift);
                    motion.center = add(motion.center, shift);
                    corrected = true;
                }
            }
            if let Some(mesh) = mesh {
                for part_index in 0..self.parts.len() {
                    let owner = self.parts[part_index].owner;
                    if owner == WORLD {
                        continue;
                    }
                    let shape = self.world_shape(part_index);
                    let Some((gap, normal, _)) = shape_mesh_nearest(shape, mesh) else {
                        continue;
                    };
                    if !gap.is_finite() || !finite3(normal) {
                        return Err(OrientedComposite3dError::InvalidBody);
                    }
                    if gap >= 0.0 {
                        continue;
                    }
                    let penetration = -gap;
                    let motion = &mut self.motions[owner];
                    let shift = scale(normal, penetration);
                    motion.center = sub(motion.center, shift);
                    motion.com = sub(motion.com, shift);
                    corrected = true;
                }
            }
            if !corrected {
                break;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_lines)]
    fn collect_contacts(
        &self,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<Vec<Constraint>, OrientedComposite3dError> {
        let mut constraints = Vec::new();
        for (a, b) in self.contact_pairs() {
            let shape_a = self.world_shape(a);
            let shape_b = self.world_shape(b);
            let tolerance = part_pair_tolerance(shape_a, shape_b);
            let Some(manifold) = part_pair_manifold(shape_a, shape_b, tolerance) else {
                continue;
            };
            let owner_a = self.parts[a].owner;
            let owner_b = self.parts[b].owner;
            let restitution = self.parts[a].restitution.max(self.parts[b].restitution);
            // A fixed surface prescribes tangential friction; two dynamic
            // bodies use the larger friction.
            let friction = if owner_b == WORLD {
                self.parts[b].friction
            } else if owner_a == WORLD {
                self.parts[a].friction
            } else {
                self.parts[a].friction.max(self.parts[b].friction)
            };
            if constraints.len() >= MAX_CONTACTS_3D {
                return Err(OrientedComposite3dError::Capacity);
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
                    return Err(OrientedComposite3dError::InvalidBody);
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
                    return Err(OrientedComposite3dError::InvalidBody);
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
        if let Some(mesh) = mesh {
            self.collect_mesh_contacts(mesh, &mut constraints)?;
        }
        Ok(constraints)
    }

    /// Appends one static-mesh contact constraint per penetrating/touching
    /// triangle manifold for every dynamic part, matching the triangle core's
    /// normal convention (normal from the dynamic shape toward the mesh) and
    /// per-triangle tolerance/band. Mesh contacts have `b == WORLD`, use the
    /// part's own restitution and friction against the material-less mesh, and
    /// are ordered by part index, then ascending triangle index.
    #[allow(clippy::too_many_lines)]
    fn collect_mesh_contacts(
        &self,
        mesh: &TriangleMesh3D,
        constraints: &mut Vec<Constraint>,
    ) -> Result<(), OrientedComposite3dError> {
        if mesh.is_empty() {
            return Ok(());
        }
        let mut examined = 0usize;
        let mut candidates: Vec<u32> = Vec::new();
        for part_index in 0..self.parts.len() {
            let part = self.parts[part_index];
            let owner_a = part.owner;
            if owner_a == WORLD {
                continue;
            }
            let shape = self.world_shape(part_index);
            mesh_candidates(
                shape,
                mesh,
                self.tolerance_margin,
                &mut candidates,
                &mut examined,
            )?;
            let motion_a = self.motions[owner_a];
            for &triangle_raw in &candidates {
                let triangle = mesh.triangle(triangle_raw as usize);
                let tolerance = triangle_contact_tolerance(shape, &triangle);
                let Some(manifold) =
                    shape_triangle_contact_with_tolerance(shape, &triangle, tolerance)
                else {
                    continue;
                };
                if constraints.len() >= MAX_CONTACTS_3D {
                    return Err(OrientedComposite3dError::Capacity);
                }
                let normal = manifold.normal;
                if !finite3(normal) || (norm(normal) - 1.0).abs() > 1e-6 {
                    return Err(OrientedComposite3dError::InvalidBody);
                }
                let (t1, t2) = tangent_basis(normal);
                let mut points = [PointState::default(); 4];
                let mut count = 0usize;
                for index in 0..manifold.count {
                    let contact = manifold.points[index];
                    if !finite3(contact.position) || !contact.penetration.is_finite() {
                        return Err(OrientedComposite3dError::InvalidBody);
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
                        return Err(OrientedComposite3dError::InvalidBody);
                    }
                    let normal_speed = dot(motion_a.point_velocity(arm_a), normal);
                    let target_vn = if normal_speed > RESTITUTION_VELOCITY_THRESHOLD {
                        -part.restitution * normal_speed
                    } else {
                        0.0
                    };
                    points[count] = PointState {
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
                constraints.push(Constraint {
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

    /// Tries a multi-point normal block solve; `None` falls back to
    /// projected Gauss-Seidel.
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

    #[allow(clippy::too_many_lines)]
    fn settle(
        &mut self,
        constraints: &[Constraint],
        gravity: [f64; 3],
        dt: f64,
        mesh_contacts: bool,
    ) {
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
        // Mesh scenes use the triangle core's slope-sleep safeguard: a supported
        // body may only sleep when its post-solve residual speed is at most 5%
        // of the gravity impulse for this tick (or the usual linear threshold).
        // This keeps low-friction bodies sliding on slopes awake while leaving
        // the composite-only sleep model bit-for-bit unchanged.
        let equilibrium_limit = if mesh_contacts {
            let gravity_impulse = norm(gravity) * dt;
            if gravity_impulse > 0.0 {
                (0.05 * gravity_impulse).min(SLEEP_LINEAR_VELOCITY_3D)
            } else {
                SLEEP_LINEAR_VELOCITY_3D
            }
        } else {
            SLEEP_LINEAR_VELOCITY_3D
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
                    let center = [dot(motion.com, e1), dot(motion.com, e2)];
                    point_in_convex_hull(&hull, center, tolerance)
                }
            } else {
                contacts.len() >= 2
                    || (contacts.len() == 1 && norm(sub(contacts[0], motion.com)) <= tolerance)
            };
            motion.sleeping = rest
                && balanced
                && sleep_speed_3d(
                    motion.velocity,
                    motion.angular_velocity,
                    motion.sleep_radius,
                ) <= equilibrium_limit;
            if motion.sleeping {
                motion.velocity = [0.0; 3];
                motion.angular_velocity = [0.0; 3];
            }
        }
    }

    /// Conservative lower bound on the earliest impact time over all dynamic
    /// body pairs (dynamic-dynamic and dynamic-static) and, when a static
    /// triangle mesh is present, every dynamic part against candidate mesh
    /// triangles.
    fn earliest_impact(
        &self,
        remaining: f64,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<Option<f64>, OrientedComposite3dError> {
        let mut earliest: Option<f64> = None;
        let dynamic_count = self.dynamic_ranges.len();
        for i in 0..dynamic_count {
            let range_i = self.dynamic_ranges[i];
            let motion_i = self.motions[range_i.motion];
            for range_j in &self.dynamic_ranges[(i + 1)..] {
                let motion_j = self.motions[range_j.motion];
                if !body_pair_may_impact(&motion_i, &motion_j, remaining) {
                    continue;
                }
                for a in range_i.start..range_i.end {
                    for b in range_j.start..range_j.end {
                        if let Some(time) = self.pair_sweep_time(a, b, remaining) {
                            earliest = Some(earliest.map_or(time, |current| current.min(time)));
                        }
                    }
                }
            }
            for range_s in &self.static_ranges {
                if !static_pair_may_impact(&motion_i, range_s.center, range_s.radius, remaining) {
                    continue;
                }
                for a in range_i.start..range_i.end {
                    for b in range_s.start..range_s.end {
                        if let Some(time) = self.pair_sweep_time(a, b, remaining) {
                            earliest = Some(earliest.map_or(time, |current| current.min(time)));
                        }
                    }
                }
            }
        }
        if let Some(mesh) = mesh
            && let Some(time) = self.mesh_earliest_impact(mesh, remaining)?
        {
            earliest = Some(earliest.map_or(time, |current| current.min(time)));
        }
        Ok(earliest)
    }

    /// Conservative lower bound on the earliest dynamic-part/mesh impact over
    /// the remaining horizon, mirroring the standalone triangle solver's broad
    /// phase reach and `swept_lower_bound` (including the composite orbit term).
    fn mesh_earliest_impact(
        &self,
        mesh: &TriangleMesh3D,
        remaining: f64,
    ) -> Result<Option<f64>, OrientedComposite3dError> {
        if mesh.is_empty() {
            return Ok(None);
        }
        let mut earliest: Option<f64> = None;
        let mut examined = 0usize;
        let mut candidates: Vec<u32> = Vec::new();
        for part_index in 0..self.parts.len() {
            let part = self.parts[part_index];
            if part.owner == WORLD {
                continue;
            }
            let shape = self.world_shape(part_index);
            let motion = self.motions[part.owner];
            let (center, _) = self.part_pose(part_index);
            let arm = sub(center, motion.com);
            let com_velocity = motion.velocity;
            let angular_velocity = motion.angular_velocity;
            if !finite3(center)
                || !finite3(com_velocity)
                || !finite3(angular_velocity)
                || !finite3(arm)
            {
                continue;
            }
            let spin = norm(angular_velocity) * (norm(arm) + shape_bounding_radius(shape));
            let reach = (norm(com_velocity) + spin) * remaining + self.tolerance_margin;
            let aabb = shape.aabb();
            let min = [
                aabb.center[0] - aabb.half_extents[0] - reach,
                aabb.center[1] - aabb.half_extents[1] - reach,
                aabb.center[2] - aabb.half_extents[2] - reach,
            ];
            let max = [
                aabb.center[0] + aabb.half_extents[0] + reach,
                aabb.center[1] + aabb.half_extents[1] + reach,
                aabb.center[2] + aabb.half_extents[2] + reach,
            ];
            mesh.query_aabb_raw(min, max, &mut candidates);
            examined += candidates.len();
            if examined > MAX_BROADPHASE_CANDIDATES_3D {
                return Err(OrientedComposite3dError::Capacity);
            }
            for &triangle_raw in &candidates {
                let triangle = mesh.triangle(triangle_raw as usize);
                let band = triangle_contact_band(shape, &triangle);
                let Some((gap, normal)) = shape_triangle_proximity(shape, &triangle) else {
                    continue;
                };
                if gap <= band {
                    continue;
                }
                let tolerance = triangle_contact_tolerance(shape, &triangle);
                if let Some(lower) = swept_lower_bound(
                    shape,
                    center,
                    com_velocity,
                    angular_velocity,
                    norm(arm),
                    &triangle,
                    normal,
                    tolerance,
                    remaining,
                ) {
                    let candidate = lower.max(0.0);
                    earliest = Some(match earliest {
                        Some(current) => current.min(candidate),
                        None => candidate,
                    });
                }
            }
        }
        Ok(earliest)
    }

    fn pair_sweep_time(&self, a: usize, b: usize, remaining: f64) -> Option<f64> {
        let shape_a = self.world_shape(a);
        let shape_b = self.world_shape(b);
        let band = part_pair_band(shape_a, shape_b);
        let gap = shape_pair_gap(shape_a, shape_b);
        if !gap.is_finite() || gap <= band {
            // Near-contact pairs are advanced in band-limited substeps instead
            // of being swept.
            return None;
        }
        let tolerance = part_pair_tolerance(shape_a, shape_b);
        let kin_a = self.part_kinematics(a);
        let kin_b = self.part_kinematics(b);
        let time = pair_sweep_lower_bound(&kin_a, &kin_b, remaining, tolerance)?;
        Some(time.max(0.0))
    }

    /// Safe substep limit for pairs currently inside their near-contact band,
    /// including dynamic parts inside a mesh triangle's near-contact band.
    fn contact_advance_limit(
        &self,
        remaining: f64,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<f64, OrientedComposite3dError> {
        let mut limit = remaining;
        for (a, b) in self.contact_pairs() {
            let shape_a = self.world_shape(a);
            let shape_b = self.world_shape(b);
            let band = part_pair_band(shape_a, shape_b);
            let gap = shape_pair_gap(shape_a, shape_b);
            if !gap.is_finite() || gap > band {
                continue;
            }
            let kin_a = self.part_kinematics(a);
            let kin_b = self.part_kinematics(b);
            let closing = pair_closing_bound(&kin_a, &kin_b);
            if closing.is_finite() && closing > 0.0 && band > 0.0 {
                let candidate = band / closing;
                if candidate.is_finite() {
                    limit = limit.min(candidate);
                }
            }
        }
        if let Some(mesh) = mesh
            && !mesh.is_empty()
        {
            {
                let mut examined = 0usize;
                let mut candidates: Vec<u32> = Vec::new();
                for part_index in 0..self.parts.len() {
                    let part = self.parts[part_index];
                    if part.owner == WORLD {
                        continue;
                    }
                    let shape = self.world_shape(part_index);
                    mesh_candidates(
                        shape,
                        mesh,
                        self.tolerance_margin,
                        &mut candidates,
                        &mut examined,
                    )?;
                    if candidates.is_empty() {
                        continue;
                    }
                    let kin = self.part_kinematics(part_index);
                    let closing = norm(kin.velocity) + kin.spin;
                    if closing <= 0.0 || !closing.is_finite() {
                        continue;
                    }
                    let allowance = shape.min_feature();
                    if allowance <= 0.0 || !allowance.is_finite() {
                        continue;
                    }
                    for &triangle_raw in &candidates {
                        let triangle = mesh.triangle(triangle_raw as usize);
                        let band = triangle_contact_band(shape, &triangle);
                        if shape_triangle_gap(shape, &triangle) <= band {
                            limit = limit.min(allowance / closing);
                            break;
                        }
                    }
                }
            }
        }
        Ok(limit)
    }

    fn run(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        continuous: bool,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<(), OrientedComposite3dError> {
        if !continuous {
            self.advance(dt)?;
            self.project_positions(iterations, mesh)?;
            let mut constraints = self.collect_contacts(mesh)?;
            self.solve_contacts(&mut constraints, iterations);
            self.settle(&constraints, gravity, dt, mesh.is_some());
            return Ok(());
        }
        let mut remaining = dt;
        for _ in 0..MAX_IMPACTS_3D {
            self.project_positions(iterations, mesh)?;
            let mut constraints = self.collect_contacts(mesh)?;
            self.solve_contacts(&mut constraints, iterations);
            if remaining <= 0.0 {
                self.settle(&constraints, gravity, dt, mesh.is_some());
                return Ok(());
            }
            let contact_limit = self.contact_advance_limit(remaining, mesh)?;
            let impact = self.earliest_impact(remaining, mesh)?;
            let advance = match impact {
                Some(time) if time > 0.0 => time.min(contact_limit).min(remaining),
                Some(_) if mesh.is_some() => {
                    (remaining * 1e-9).max(f64::MIN_POSITIVE).min(remaining)
                }
                Some(_) => {
                    // Composite-only scenes keep the historical guard: a pair
                    // outside the near-contact band reported no positive
                    // separating gap, so advancing could tunnel.
                    return Err(OrientedComposite3dError::Capacity);
                }
                None => contact_limit.min(remaining),
            };
            if advance <= 0.0 || !advance.is_finite() {
                return Err(OrientedComposite3dError::Capacity);
            }
            self.advance(advance)?;
            remaining -= advance;
        }
        Err(OrientedComposite3dError::Capacity)
    }

    #[allow(clippy::too_many_lines)]
    fn publish(&self, bodies: &mut CompositeBodies3D<'_>) -> Result<(), OrientedComposite3dError> {
        if self.motions[1..].iter().any(|motion| !motion.valid(true)) {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        let counts = self.counts;
        let mut cursor = 1usize;
        if bodies.composites.len() != counts.composites
            || bodies.obbs.len() != counts.obbs
            || bodies.capsules.len() != counts.capsules
            || bodies.spheres.len() != counts.spheres
        {
            return Err(OrientedComposite3dError::InvalidBody);
        }
        for body in bodies.composites.iter_mut() {
            let motion = self.motions[cursor];
            cursor += 1;
            body.center = motion.center;
            body.orientation = motion.orientation;
            body.velocity = motion.velocity;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
        }
        for body in bodies.obbs.iter_mut() {
            let motion = self.motions[cursor];
            cursor += 1;
            body.center = motion.center;
            body.orientation = motion.orientation;
            body.velocity = motion.velocity;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
        }
        for body in bodies.capsules.iter_mut() {
            let motion = self.motions[cursor];
            cursor += 1;
            body.center = motion.center;
            body.orientation = motion.orientation;
            body.velocity = motion.velocity;
            body.angular_velocity = motion.angular_velocity;
            body.axis = normalize_axis(quat_rotate(motion.orientation, [0.0, 1.0, 0.0]));
            body.sleeping = motion.sleeping;
        }
        for body in bodies.spheres.iter_mut() {
            let motion = self.motions[cursor];
            cursor += 1;
            body.center = motion.center;
            body.orientation = motion.orientation;
            body.velocity = motion.velocity;
            body.angular_velocity = motion.angular_velocity;
            body.sleeping = motion.sleeping;
        }
        Ok(())
    }
}

fn normalize_axis(axis: [f64; 3]) -> [f64; 3] {
    let length = norm(axis);
    if length.is_finite() && length > 0.0 {
        scale(axis, length.recip())
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn body_pair_may_impact(motion_a: &Motion3, motion_b: &Motion3, horizon: f64) -> bool {
    let delta = norm(sub(motion_b.com, motion_a.com));
    let gap = delta - motion_a.bounding_radius - motion_b.bounding_radius;
    if gap <= 0.0 {
        return true;
    }
    let relative_speed = norm(sub(motion_b.velocity, motion_a.velocity));
    gap <= relative_speed * horizon
}

fn static_pair_may_impact(
    motion: &Motion3,
    center_b: [f64; 3],
    radius_b: f64,
    horizon: f64,
) -> bool {
    let delta = norm(sub(center_b, motion.com));
    let gap = delta - motion.bounding_radius - radius_b;
    if gap <= 0.0 {
        return true;
    }
    gap <= norm(motion.velocity) * horizon
}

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

/// AABB candidate query for one part against the mesh; `margin` is the world's
/// `tolerance_margin` (a superset of the contact band, see the divergence notes
/// on [`step_oriented_scene_with_mesh_3d`]).
fn mesh_candidates(
    shape: CompositeWorldShape,
    mesh: &TriangleMesh3D,
    margin: f64,
    candidates: &mut Vec<u32>,
    examined: &mut usize,
) -> Result<(), OrientedComposite3dError> {
    let aabb = shape.aabb();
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
    mesh.query_aabb_raw(min, max, candidates);
    *examined += candidates.len();
    if *examined > MAX_BROADPHASE_CANDIDATES_3D {
        return Err(OrientedComposite3dError::Capacity);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn step_world(
    bodies: &mut CompositeBodies3D<'_>,
    statics: &CompositeStatics3D<'_>,
    mesh: Option<&TriangleMesh3D>,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), OrientedComposite3dError> {
    let mut world = World::build(bodies, statics)?;
    world.prepare(gravity, dt, iterations)?;
    world.run(gravity, dt, iterations, continuous, mesh)?;
    world.publish(bodies)
}

/// Advances oriented composite bodies (plus optional dynamic OBBs, capsules
/// and spheres) with full 3D angular dynamics, aggregate part-pair contacts,
/// friction, restitution, position correction, sleeping and optional
/// conservative CCD.
///
/// `continuous = false` integrates the whole tick and resolves the contacts
/// found at the end pose. `continuous = true` advances conservatively to a
/// lower bound of the earliest impact, resolves it and continues with the
/// remaining time. Inputs are validated before any body is modified; an error
/// leaves every input slice unchanged.
///
/// # Errors
/// Returns [`OrientedComposite3dError::Capacity`] when a body, static, part,
/// contact or impact budget is exceeded, [`OrientedComposite3dError::InvalidBody`]
/// for malformed bodies, statics or non-finite motion, and
/// [`OrientedComposite3dError::InvalidConfig`] for a bad timestep, gravity or
/// iteration count.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_composites_3d(
    bodies: &mut CompositeBodies3D<'_>,
    statics: &CompositeStatics3D<'_>,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), OrientedComposite3dError> {
    step_world(bodies, statics, None, gravity, dt, iterations, continuous)
}

/// Continuous composite scene step; see [`step_oriented_composites_3d`].
///
/// # Errors
/// Same validation and capacity errors as [`step_oriented_composites_3d`].
pub fn step_oriented_composites_3d_ccd(
    bodies: &mut CompositeBodies3D<'_>,
    statics: &CompositeStatics3D<'_>,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedComposite3dError> {
    step_world(bodies, statics, None, gravity, dt, iterations, true)
}

/// Advances oriented composites, boxes, capsules and spheres against static
/// composites, boxes, capsules, spheres **and a static oriented triangle mesh**
/// in one sequential-impulse pass.
///
/// This is the composite-inclusive scene step extended with the exact
/// triangle-mesh contacts and conservative CCD of [`crate::oriented_triangle_3d`]:
/// dynamic-dynamic and dynamic-static pairs use the composite world's exact
/// manifolds, while every dynamic part (composite parts included, with the
/// orbit-aware sweep bound) additionally resolves contacts against the mesh
/// triangles. Mesh contacts use the part's own friction/restitution against the
/// material-less mesh; mesh scenes use the triangle core's slope-sleep speed
/// limit in the `settle` pass. `continuous = false` integrates the whole
/// tick at the end pose; `continuous = true` advances conservatively to the
/// earliest pair or mesh impact. All inputs are validated before mutation; an
/// error leaves every slice unchanged.
///
/// # Divergence from the standalone triangle core
/// The mesh contacts, tolerances, sweep bound and slope-sleep speed limit come
/// from [`crate::oriented_triangle_3d`], but this combined world intentionally
/// differs from `step_oriented_bodies_against_mesh_3d[_ccd]` in a few ways:
/// - **Candidate culling**: mesh queries use the world's `tolerance_margin`
///   (4x the largest dynamic/static part extent) instead of the standalone
///   per-part broadphase margin. Every triangle inside a part's contact band is
///   guaranteed to be a candidate (the band is bounded by a fraction of the
///   part extent plus epsilon), so this can only add candidates, never miss a
///   contact; candidates are examined per part index in BVH query order.
/// - **Sleep**: resting uses the composite support graph, the COM-in-contact-
///   hull balance and the triangle core's slope speed limit (`0.05*|g|*dt` for
///   mesh scenes) rather than the standalone single-body wrench model. Like the
///   standalone core, a tilted capsule contacting a mesh at one rounded end cap
///   can keep slowly rolling (no rolling resistance).
/// - **Contact order**: pair constraints are generated first, then mesh
///   constraints in part-index order and candidate-triangle order; mesh
///   contacts are material-less and use each part's own friction/restitution.
/// - **CCD**: each part's conservative reach is
///   `(|v_com| + |omega|*(|arm| + bounding_radius))*remaining + tolerance_margin`
///   with a band substep limit, combined with the pair sweeps in the same
///   sequential loop rather than a closed-form time of impact. This is the
///   same conservative lower-bound scheme as the standalone core.
///
/// # Errors
/// Returns [`OrientedComposite3dError::Capacity`] when a body, static, part,
/// contact, candidate or impact budget is exceeded,
/// [`OrientedComposite3dError::InvalidBody`] for malformed bodies, statics,
/// mesh contacts or non-finite motion, and
/// [`OrientedComposite3dError::InvalidConfig`] for a bad timestep, gravity or
/// iteration count.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_scene_with_mesh_3d(
    bodies: &mut CompositeBodies3D<'_>,
    statics: &CompositeStatics3D<'_>,
    mesh: &TriangleMesh3D,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedComposite3dError> {
    step_world(bodies, statics, Some(mesh), gravity, dt, iterations, false)
}

/// Continuous variant of [`step_oriented_scene_with_mesh_3d`] with
/// conservative CCD for dynamic shapes and composite parts against the mesh
/// combined with the composite world's pair sweeps.
///
/// # Errors
/// Same validation and capacity errors as [`step_oriented_scene_with_mesh_3d`].
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_scene_with_mesh_3d_ccd(
    bodies: &mut CompositeBodies3D<'_>,
    statics: &CompositeStatics3D<'_>,
    mesh: &TriangleMesh3D,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedComposite3dError> {
    step_world(bodies, statics, Some(mesh), gravity, dt, iterations, true)
}
