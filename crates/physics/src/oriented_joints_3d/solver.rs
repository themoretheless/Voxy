//! Joint-enabled stepping loop for oriented 3D bodies: gravity, spring forces,
//! contacts, joints, position projection, sequential impulse solving, sleeping
//! and bounded adaptive-substep CCD.
use super::contacts::{
    ContactConstraint, collect_contacts, project_contacts_once, project_mesh_once,
    solve_contacts_once,
};
use super::joints::{
    apply_spring_forces, build_velocity_constraints, project_joints_once, solve_joints_once,
};
use super::world::{JointBodies3D, JointStatics3D, WORLD, World};
use super::{
    CCD_MOTION_FRACTION, MAX_ITERATIONS, MAX_SUBSTEPS_3D, OrientedJoints3dError,
    SLEEP_LINEAR_VELOCITY_3D,
};
use crate::math::{cross, dot, finite3, norm, scale, sub};
use crate::oriented_3d::{advance_orientation, quat_rotate};
use crate::oriented_triangle_3d::TriangleMesh3D;

/// Velocity/awake state saved before a CCD substep probe so the probe's
/// `prepare` can be rolled back and re-run for the chosen substep duration.
#[derive(Clone, Copy, Debug)]
struct VelocityState {
    velocity: [f64; 3],
    angular_velocity: [f64; 3],
    sleeping: bool,
}

/// Largest substep duration for which a body with `initial_speed` and
/// `acceleration` moves at most `limit` under
/// `displacement = initial_speed * dt + acceleration * dt^2` (the triangle
/// bound on the post-prepare velocity times `dt`). Returns `f64::INFINITY` when
/// both speeds are zero, and `0.0` for non-finite input.
fn max_substep_duration(initial_speed: f64, acceleration: f64, limit: f64) -> f64 {
    if !(initial_speed.is_finite()
        && acceleration.is_finite()
        && limit.is_finite()
        && initial_speed >= 0.0
        && acceleration >= 0.0
        && limit > 0.0)
    {
        return 0.0;
    }
    if acceleration <= 0.0 {
        if initial_speed <= 0.0 {
            f64::INFINITY
        } else {
            limit / initial_speed
        }
    } else {
        let discriminant = initial_speed * initial_speed + 4.0 * acceleration * limit;
        if !(discriminant.is_finite() && discriminant >= 0.0) {
            return 0.0;
        }
        (-initial_speed + discriminant.sqrt()) / (2.0 * acceleration)
    }
}

impl World {
    /// Applies spring forces at the start-of-step pose and then adds gravity to
    /// awake bodies. `sleep::wake_step` (called by the stepping loop before and
    /// after each advance) is responsible for waking jointed bodies; this
    /// function only keeps bodies that are already awake integrating and
    /// defensively wakes a "sleeping" body whose residual speed exceeds
    /// [`SLEEP_LINEAR_VELOCITY_3D`].
    ///
    /// Spring forces (including damping) are evaluated before gravity is added
    /// to velocities, so a spring at rest has no gravity-induced damping bias
    /// and its discrete equilibrium matches the continuous Hooke equilibrium.
    fn prepare(&mut self, gravity: [f64; 3], dt: f64) -> Result<(), OrientedJoints3dError> {
        for motion in self.motions.iter_mut().skip(1) {
            let speed = sleep_speed(
                motion.velocity,
                motion.angular_velocity,
                motion.sleep_radius,
            );
            // Sleeping bodies stay asleep (zero residual velocity) regardless
            // of joints; a nonzero residual above the sleep threshold wakes
            // them, and `sleep::wake_step` handles all external/joint wake
            // conditions.
            if motion.sleeping && speed <= SLEEP_LINEAR_VELOCITY_3D {
                motion.velocity = [0.0; 3];
                motion.angular_velocity = [0.0; 3];
            } else {
                motion.sleeping = false;
            }
            if !motion.valid(true) {
                return Err(OrientedJoints3dError::InvalidBody);
            }
        }
        apply_spring_forces(self, dt)?;
        for motion in &mut self.motions[1..] {
            if !motion.sleeping {
                motion.velocity[0] += gravity[0] * dt;
                motion.velocity[1] += gravity[1] * dt;
                motion.velocity[2] += gravity[2] * dt;
            }
            if !motion.valid(true) {
                return Err(OrientedJoints3dError::InvalidBody);
            }
        }
        Ok(())
    }

    /// Advances centre of mass and orientation by `time` seconds using the
    /// current velocities.
    fn advance(&mut self, time: f64) -> Result<(), OrientedJoints3dError> {
        for motion in &mut self.motions[1..] {
            motion.com[0] += motion.velocity[0] * time;
            motion.com[1] += motion.velocity[1] * time;
            motion.com[2] += motion.velocity[2] * time;
            if motion.angular_velocity != [0.0, 0.0, 0.0] && time != 0.0 {
                motion.orientation =
                    advance_orientation(motion.orientation, motion.angular_velocity, time)
                        .ok_or(OrientedJoints3dError::InvalidBody)?;
            }
            motion.center = sub(
                motion.com,
                quat_rotate(motion.orientation, motion.com_local),
            );
            if !motion.valid(true) {
                return Err(OrientedJoints3dError::InvalidBody);
            }
        }
        Ok(())
    }

    /// Alternating contact and joint position projection until convergence or
    /// the iteration bound. Contacts are projected first, then joints, so
    /// joint anchors end each pass as close to exact as the iteration budget
    /// allows.
    fn project_positions(
        &mut self,
        iterations: usize,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<(), OrientedJoints3dError> {
        for _ in 0..iterations {
            let mut changed = project_contacts_once(self);
            if let Some(mesh) = mesh {
                changed |= project_mesh_once(self, mesh)?;
            }
            changed |= project_joints_once(self)?;
            if !changed {
                break;
            }
        }
        Ok(())
    }

    /// Collects contacts and joint velocity constraints, then runs at most
    /// `iterations` combined projected Gauss-Seidel passes. Returns the
    /// contact constraints for the sleeping pass.
    fn solve_velocities(
        &mut self,
        dt: f64,
        iterations: usize,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<Vec<ContactConstraint>, OrientedJoints3dError> {
        let mut contacts = collect_contacts(self, mesh)?;
        let mut joints = build_velocity_constraints(self, dt);
        for _ in 0..iterations {
            let mut changed = solve_contacts_once(self, &mut contacts);
            changed |= solve_joints_once(self, &mut joints);
            if !changed {
                break;
            }
        }
        // Rigid joint chains that follow a moving world anchor or an active
        // motor converge slowly under PGS because blocks share bodies (for
        // example a body welded to a rotating target and a second body welded
        // to the first: resetting the first block each pass leaves only a small
        // fraction of the correction for the downstream weld). A bounded
        // joint-only refinement pass after the combined contact/joint solve
        // lets multi-hop anchor velocity/angular velocity propagate to the
        // chain without changing contact behaviour or the iteration budget of
        // static scenes.
        if joints_need_refinement(self) {
            let budget = iterations
                .saturating_mul(24)
                .min(JOINT_REFINEMENT_ITERATIONS_3D);
            for _ in 0..budget {
                if !solve_joints_once(self, &mut joints) {
                    break;
                }
            }
        }
        Ok(contacts)
    }

    /// Support-graph sleeping with a contact-hull balance test around the
    /// centre of mass, mirroring the composite core. Jointed bodies never
    /// sleep.
    /// Static-load equilibrium probe for jointed islands.
    ///
    /// Starting from rest, applies gravity and spring impulses, then solves
    /// contacts and joints for one load step at the current pose. A pose that
    /// is genuinely supported (hanging hinge, resting stack, limit carrying the
    /// gravity load, balanced spring chain) leaves only solver residual, while
    /// a turning point, a hinge limit that gravity pulls away from, or an
    /// unbalanced spring produces motion. Returns a per-motion flag; the probe
    /// restores all velocities and sleeping flags before returning.
    #[allow(clippy::too_many_lines)]
    fn static_load_probe(
        &mut self,
        constraints: &[ContactConstraint],
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Vec<bool> {
        let count = self.motions.len();
        let saved: Vec<(f64, f64, f64, f64, f64, f64, bool)> = self.motions[1..]
            .iter()
            .map(|motion| {
                (
                    motion.velocity[0],
                    motion.velocity[1],
                    motion.velocity[2],
                    motion.angular_velocity[0],
                    motion.angular_velocity[1],
                    motion.angular_velocity[2],
                    motion.sleeping,
                )
            })
            .collect();
        for motion in &mut self.motions[1..] {
            motion.velocity = [0.0; 3];
            motion.angular_velocity = [0.0; 3];
            motion.sleeping = false;
        }
        let _ = apply_spring_forces(self, dt);
        for motion in &mut self.motions[1..] {
            motion.velocity[0] += gravity[0] * dt;
            motion.velocity[1] += gravity[1] * dt;
            motion.velocity[2] += gravity[2] * dt;
        }
        let mut probe_contacts = constraints.to_vec();
        let mut probe_joints = build_velocity_constraints(self, dt);
        let probe_iterations = iterations.saturating_mul(4).clamp(16, 128);
        for _ in 0..probe_iterations {
            let mut changed = solve_contacts_once(self, &mut probe_contacts);
            changed |= solve_joints_once(self, &mut probe_joints);
            if !changed {
                break;
            }
        }
        let mut disturbed = vec![false; count];
        for index in 1..count {
            let motion = &self.motions[index];
            let speed = sleep_speed(
                motion.velocity,
                motion.angular_velocity,
                motion.sleep_radius,
            );
            disturbed[index] = speed > SLEEP_LOAD_PROBE_SPEED_3D;
        }
        for (motion, state) in self.motions[1..].iter_mut().zip(saved) {
            motion.velocity = [state.0, state.1, state.2];
            motion.angular_velocity = [state.3, state.4, state.5];
            motion.sleeping = state.6;
        }
        disturbed
    }

    #[allow(clippy::too_many_lines)]
    fn settle(
        &mut self,
        constraints: &[ContactConstraint],
        gravity: [f64; 3],
        dt: f64,
        mesh_contacts: bool,
        iterations: usize,
    ) {
        if !self.joints.is_empty() {
            let load_disturbed = self.static_load_probe(constraints, gravity, dt, iterations);
            super::sleep::settle_jointed(
                self,
                constraints,
                gravity,
                dt,
                mesh_contacts,
                &load_disturbed,
            );
            return;
        }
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
        // of this tick's gravity impulse (or the usual linear threshold). This
        // keeps low-friction bodies sliding on mesh slopes awake while leaving
        // the joint-only sleep model bit-for-bit unchanged.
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
            if self.jointed.get(index).copied().unwrap_or(false) {
                motion.sleeping = false;
                continue;
            }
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
                && sleep_speed(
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

    /// Runs one full substep: gravity/springs, integration, position
    /// projection, velocity solving and sleeping.
    fn step_substep(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<(), OrientedJoints3dError> {
        if !self.joints.is_empty() {
            let before = super::contacts::collect_contacts(self, None)?;
            super::sleep::wake_step(self, gravity, dt, &before)?;
        }
        self.prepare(gravity, dt)?;
        self.advance(dt)?;
        if !self.joints.is_empty() {
            let after = super::contacts::collect_contacts(self, None)?;
            super::sleep::wake_step(self, gravity, dt, &after)?;
        }
        self.project_positions(iterations, mesh)?;
        let contacts = self.solve_velocities(dt, iterations, mesh)?;
        let mesh_contacts = mesh.is_some_and(|mesh| !mesh.is_empty());
        self.settle(&contacts, gravity, dt, mesh_contacts, iterations);
        Ok(())
    }

    /// Per-motion CCD displacement limit.
    ///
    /// Each dynamic body may move at most
    /// `CCD_MOTION_FRACTION * (min_feature + 2 * body_min_feature)` linear or
    /// rotational rim displacement per substep, where `min_feature` is the
    /// world's global smallest feature (dynamic, static or composite part) and
    /// `body_min_feature` is the smallest feature of that motion's own parts.
    /// The global term keeps the bound conservative against every static or
    /// dynamic obstacle; the body term scales the allowance with the moving
    /// body so a large body cannot be forced to substep by an unrelated small
    /// body's accelerate-and-stop motion. Safety: to pass from disjoint on one
    /// side of a static obstacle to disjoint on the other side, the centre of
    /// mass must move at least `2 * (E_body + E_obstacle)` where each `E` is the
    /// shape's smallest half extent, which is at least its `min_feature`; for a
    /// zero-thickness mesh triangle `E_obstacle = 0`. Since
    /// `limit <= 0.25 * min_feature + 0.5 * body_min_feature < 2 * body_min_feature`,
    /// and for two dynamic bodies the combined movement is
    /// `<= 0.75 * (min_feature_i + min_feature_j) < 2 * (E_i + E_j)`, no body can
    /// jump across a thin obstacle or another body without an overlapping
    /// substep endpoint. Joint anchors are included in the rotational rim
    /// radius below, so anchor arms are covered as well.
    fn motion_limits(&self) -> Vec<f64> {
        let mut features = vec![f64::INFINITY; self.motions.len()];
        for part in &self.parts {
            if part.owner != WORLD {
                features[part.owner] = features[part.owner].min(part.shape.min_feature());
            }
        }
        features
            .into_iter()
            .enumerate()
            .map(|(index, feature)| {
                if index == WORLD {
                    return f64::INFINITY;
                }
                let body_feature = if feature.is_finite() && feature > 0.0 {
                    feature
                } else {
                    self.min_feature
                };
                CCD_MOTION_FRACTION * (self.min_feature + 2.0 * body_feature)
            })
            .collect()
    }

    /// Per-motion radius used by the CCD movement bound: the larger of the
    /// body's bounding radius and the furthest joint anchor arm, so an
    /// off-centre anchor cannot sweep further than the bound without being
    /// accounted for.
    fn motion_radii(&self) -> Vec<f64> {
        let mut radii: Vec<f64> = self
            .motions
            .iter()
            .map(|motion| motion.bounding_radius)
            .collect();
        for joint in &self.joints {
            for binding in [&joint.a, &joint.b] {
                if binding.motion != WORLD {
                    let motion = &self.motions[binding.motion];
                    let arm = norm(sub(binding.local_anchor, motion.com_local));
                    if arm.is_finite() {
                        radii[binding.motion] = radii[binding.motion].max(arm);
                    }
                }
            }
        }
        radii
    }

    /// Worst per-body motion ratio over `dt` from the current velocities:
    /// linear displacement and rotational rim displacement of parts and joint
    /// anchors, each divided by that body's own CCD displacement limit. A ratio
    /// at most 1.0 means every body respects its limit; larger values drive the
    /// substep shrink.
    ///
    /// For a body whose joint follows a moving world anchor, the target anchor
    /// point speed and frame angular speed are added as constant velocity terms
    /// (see [`World::anchor_linear_speed`]) so the body substeps enough to
    /// inherit a fast platform's motion without being projected across a thin
    /// obstacle.
    fn motion_ratio_with(&self, radii: &[f64], limits: &[f64], dt: f64) -> f64 {
        let mut worst = 0.0_f64;
        for (index, motion) in self.motions.iter().enumerate().skip(1) {
            if motion.sleeping {
                continue;
            }
            let anchor_linear = self.anchor_linear_speed.get(index).copied().unwrap_or(0.0);
            let anchor_angular = self.anchor_angular_speed.get(index).copied().unwrap_or(0.0);
            let linear = (norm(motion.velocity) + anchor_linear) * dt;
            let radius = radii.get(index).copied().unwrap_or(0.0);
            let angular = (norm(motion.angular_velocity) + anchor_angular) * dt * radius;
            let bound = linear.max(angular);
            let limit = limits.get(index).copied().unwrap_or(0.0);
            if !(limit.is_finite() && limit > 0.0) {
                return f64::INFINITY;
            }
            worst = worst.max(bound / limit);
        }
        worst
    }

    fn velocity_snapshot(&self) -> Vec<VelocityState> {
        self.motions[1..]
            .iter()
            .map(|motion| VelocityState {
                velocity: motion.velocity,
                angular_velocity: motion.angular_velocity,
                sleeping: motion.sleeping,
            })
            .collect()
    }

    fn restore_velocities(&mut self, snapshot: &[VelocityState]) {
        for (motion, state) in self.motions[1..].iter_mut().zip(snapshot) {
            motion.velocity = state.velocity;
            motion.angular_velocity = state.angular_velocity;
            motion.sleeping = state.sleeping;
        }
    }

    /// Runs one tick, either discrete (`continuous == false`) or split into
    /// motion-limited adaptive substeps (`continuous == true`).
    fn run(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        continuous: bool,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<(), OrientedJoints3dError> {
        if !continuous {
            return self.step_substep(gravity, dt, iterations, mesh);
        }
        self.run_continuous(gravity, dt, iterations, mesh)
    }

    /// Continuous tick with acceleration-inclusive adaptive substepping.
    ///
    /// Velocities after [`Self::prepare`] are recomputed for every substep, so
    /// gravity, spring forces and any velocity changes left by the previous
    /// substep's joint/motor/limit solve are all included in the movement bound
    /// before the body advances. Starting from rest therefore cannot tunnel a
    /// thin obstacle under gravity or spring acceleration.
    ///
    /// The substep duration is chosen from the current velocities and their
    /// acceleration so that each body's linear and rotational rim displacement
    /// stays within its own CCD limit
    /// `CCD_MOTION_FRACTION * (min_feature + 2 * body_min_feature)` (see
    /// [`Self::motion_limits`]); the actual motion ratio after preparing a
    /// substep is verified and the substep shrunk if a nonlinear (for example
    /// multi-spring damping) term exceeded the estimate. A body therefore
    /// substeps only for its own motion and the shared-parameter constraints on
    /// it, never merely because an unrelated body is accelerating. Total work
    /// is bounded by [`MAX_SUBSTEPS_3D`]: if the acceleration-inclusive
    /// full-tick estimate or the adaptive loop needs more substeps, the tick
    /// fails with [`OrientedJoints3dError::Capacity`] and publishes nothing.
    #[allow(clippy::too_many_lines)]
    fn run_continuous(
        &mut self,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
        mesh: Option<&TriangleMesh3D>,
    ) -> Result<(), OrientedJoints3dError> {
        let limits = self.motion_limits();
        if limits[1..]
            .iter()
            .any(|limit| !(limit.is_finite() && *limit > 0.0))
        {
            return Err(OrientedJoints3dError::InvalidBody);
        }
        let radii = self.motion_radii();
        if !self.joints.is_empty() {
            let before = super::contacts::collect_contacts(self, None)?;
            super::sleep::wake_step(self, gravity, dt, &before)?;
        }
        let initial = self.velocity_snapshot();
        // Probe the in-tick velocity change over the whole tick. For a single
        // spring per body, gravity and spring impulses make the post-prepare
        // velocity affine in the substep duration, so this yields the exact
        // per-body linear/angular acceleration to size the first substep.
        self.prepare(gravity, dt)?;
        let probe = self.velocity_snapshot();
        let mut linear_acceleration = vec![[0.0; 3]; self.motions.len()];
        let mut angular_acceleration = vec![[0.0; 3]; self.motions.len()];
        for index in 1..self.motions.len() {
            linear_acceleration[index] = scale(
                sub(probe[index - 1].velocity, initial[index - 1].velocity),
                dt.recip(),
            );
            angular_acceleration[index] = scale(
                sub(
                    probe[index - 1].angular_velocity,
                    initial[index - 1].angular_velocity,
                ),
                dt.recip(),
            );
        }
        self.restore_velocities(&initial);

        // Reject an excessive acceleration-driven motion budget before advancing
        // any body: the estimate is the displacement of a body accelerating
        // uniformly over the whole tick (velocity plus half the acceleration
        // term) divided by its own per-substep motion limit.
        let mut required_estimate = 1.0_f64;
        for index in 1..self.motions.len() {
            let state = initial[index - 1];
            if state.sleeping {
                continue;
            }
            let anchor_linear = self.anchor_linear_speed.get(index).copied().unwrap_or(0.0);
            let anchor_angular = self.anchor_angular_speed.get(index).copied().unwrap_or(0.0);
            let linear = (norm(state.velocity) + anchor_linear) * dt
                + 0.5 * norm(linear_acceleration[index]) * dt * dt;
            let angular = (norm(state.angular_velocity) + anchor_angular) * dt * radii[index]
                + 0.5 * norm(angular_acceleration[index]) * dt * dt * radii[index];
            let motion = linear.max(angular);
            let needed = (motion / limits[index]).ceil();
            if !needed.is_finite() {
                // Overflowing acceleration-inclusive displacement is an
                // excessive work budget, not a malformed body.
                return Err(OrientedJoints3dError::Capacity);
            }
            required_estimate = required_estimate.max(needed);
        }
        if required_estimate > MAX_SUBSTEPS_3D as f64 {
            return Err(OrientedJoints3dError::Capacity);
        }

        let mut remaining = dt;
        let mut used = 0usize;
        while remaining > 0.0 {
            if used >= MAX_SUBSTEPS_3D {
                return Err(OrientedJoints3dError::Capacity);
            }
            if !self.joints.is_empty() {
                let before = super::contacts::collect_contacts(self, None)?;
                super::sleep::wake_step(self, gravity, remaining, &before)?;
            }
            let snapshot = self.velocity_snapshot();
            // Probe the acceleration at the current state (positions and
            // centre-of-mass velocities are unchanged by `prepare`).
            self.prepare(gravity, dt)?;
            let probe = self.velocity_snapshot();
            let mut candidate = remaining;
            for index in 1..self.motions.len() {
                let state = snapshot[index - 1];
                if state.sleeping {
                    continue;
                }
                let linear_acceleration =
                    scale(sub(probe[index - 1].velocity, state.velocity), dt.recip());
                let angular_acceleration = scale(
                    sub(probe[index - 1].angular_velocity, state.angular_velocity),
                    dt.recip(),
                );
                let anchor_linear = self.anchor_linear_speed.get(index).copied().unwrap_or(0.0);
                let anchor_angular = self.anchor_angular_speed.get(index).copied().unwrap_or(0.0);
                let linear_dt = max_substep_duration(
                    norm(state.velocity) + anchor_linear,
                    norm(linear_acceleration),
                    limits[index],
                );
                let angular_dt = max_substep_duration(
                    (norm(state.angular_velocity) + anchor_angular) * radii[index],
                    norm(angular_acceleration) * radii[index],
                    limits[index],
                );
                candidate = candidate.min(linear_dt).min(angular_dt);
            }
            if !candidate.is_finite() || candidate > remaining {
                candidate = remaining;
            }
            if candidate <= 0.0 {
                return Err(OrientedJoints3dError::Capacity);
            }
            self.restore_velocities(&snapshot);

            // Prepare the candidate substep and verify every body's actual
            // motion ratio; shrink and retry if a nonlinear spring term
            // exceeded the estimate.
            let mut accepted = false;
            for _ in 0..16 {
                self.restore_velocities(&snapshot);
                self.prepare(gravity, candidate)?;
                let ratio = self.motion_ratio_with(&radii, &limits, candidate);
                if ratio <= 1.0 {
                    accepted = true;
                    break;
                }
                let shrink = if ratio.is_finite() {
                    ratio.recip().clamp(0.05, 0.95)
                } else {
                    0.5
                };
                candidate *= shrink;
                if !(candidate.is_finite() && candidate > 0.0) {
                    break;
                }
            }
            if !accepted {
                return Err(OrientedJoints3dError::Capacity);
            }

            self.advance(candidate)?;
            if !self.joints.is_empty() {
                let after = super::contacts::collect_contacts(self, None)?;
                super::sleep::wake_step(self, gravity, candidate, &after)?;
            }
            self.project_positions(iterations, mesh)?;
            let contacts = self.solve_velocities(candidate, iterations, mesh)?;
            let mesh_contacts = mesh.is_some_and(|mesh| !mesh.is_empty());
            self.settle(&contacts, gravity, candidate, mesh_contacts, iterations);
            used += 1;
            remaining = (remaining - candidate).max(0.0);
        }
        Ok(())
    }

    /// Writes motion state back to the caller's body slices. Called only after
    /// the whole tick succeeded, so errors leave inputs unchanged.
    fn publish(&self, bodies: &mut JointBodies3D<'_>) -> Result<(), OrientedJoints3dError> {
        if self.motions[1..].iter().any(|motion| !motion.valid(true)) {
            return Err(OrientedJoints3dError::InvalidBody);
        }
        let counts = self.counts;
        let mut cursor = 1usize;
        if bodies.composites.len() != counts.composites
            || bodies.obbs.len() != counts.obbs
            || bodies.capsules.len() != counts.capsules
            || bodies.spheres.len() != counts.spheres
        {
            return Err(OrientedJoints3dError::InvalidBody);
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

/// Upper bound on the joint-only refinement iterations after the combined
/// contact/joint solve for moving-anchor or motor-driven chains.
const JOINT_REFINEMENT_ITERATIONS_3D: usize = 256;

/// Residual speed (m/s, including rotational rim speed) that the static-load
/// probe may leave for a pose to count as equilibrium. A body at a turning
/// point or at a hinge limit that gravity pulls away from is not in static
/// equilibrium even though its instantaneous residual velocity is small.
const SLEEP_LOAD_PROBE_SPEED_3D: f64 = 0.01;

/// True when any joint follows a moving world anchor or has an active motor,
/// i.e. when a rigid chain may need extra joint-only passes to propagate the
/// target velocity through multiple hops.
fn joints_need_refinement(world: &World) -> bool {
    world.joints.iter().any(|joint| {
        [&joint.a, &joint.b].iter().any(|binding| {
            binding.motion == WORLD
                && (binding.fixed_velocity != [0.0; 3]
                    || binding.fixed_angular_velocity != [0.0; 3])
        }) || matches!(
            joint.kind,
            super::world::ResolvedKind::Hinge {
                motor: Some(motor),
                ..
            } if motor.max_torque > 0.0
        )
    })
}

fn sleep_speed(velocity: [f64; 3], angular_velocity: [f64; 3], radius: f64) -> f64 {
    crate::oriented_3d::sleep_speed_3d(velocity, angular_velocity, radius)
}

fn normalize_axis(axis: [f64; 3]) -> [f64; 3] {
    let length = norm(axis);
    if length.is_finite() && length > 0.0 {
        scale(axis, length.recip())
    } else {
        [0.0, 1.0, 0.0]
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

pub(super) fn convex_hull_2d(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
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

pub(super) fn point_in_convex_hull(hull: &[[f64; 2]], point: [f64; 2], tolerance: f64) -> bool {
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

pub(super) fn gravity_plane_basis(gravity: [f64; 3]) -> Option<([f64; 3], [f64; 3])> {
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

fn validate_config(
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedJoints3dError> {
    if !finite3(gravity)
        || !dt.is_finite()
        || dt <= 0.0
        || dt > 1.0
        || !(1..=MAX_ITERATIONS).contains(&iterations)
    {
        return Err(OrientedJoints3dError::InvalidConfig);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn step_world(
    bodies: &mut JointBodies3D<'_>,
    statics: &JointStatics3D<'_>,
    joints: &[super::OrientedJoint3D],
    mesh: Option<&TriangleMesh3D>,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), OrientedJoints3dError> {
    validate_config(gravity, dt, iterations)?;
    let mut world = World::build(bodies, statics, joints)?;
    world.run(gravity, dt, iterations, continuous, mesh)?;
    world.publish(bodies)
}

/// Advances oriented bodies (composites plus optional boxes, capsules and
/// spheres) with gravity, part-pair contacts, friction, restitution, sleeping
/// and the rigid joints in `joints` in one bounded step.
///
/// The step validates configuration, bodies, statics, joints and capacities
/// before touching the caller's slices, runs on private state and publishes
/// body poses and velocities only after success, so every error leaves all
/// input slices unchanged.
///
/// `continuous = false` advances the whole tick and solves contacts and joints
/// at the resulting pose. `continuous = true` splits the tick into bounded
/// adaptive substeps (`step_oriented_bodies_with_joints_3d_ccd`); see the
/// module documentation.
///
/// # Errors
/// Returns [`OrientedJoints3dError::InvalidConfig`] for non-finite gravity,
/// `dt` outside `(0, 1]` or `iterations` outside `1..=MAX_ITERATIONS`;
/// [`OrientedJoints3dError::InvalidBody`] for malformed bodies, statics or
/// non-finite motion; [`OrientedJoints3dError::InvalidJoint`] for malformed
/// joints, near-antiparallel hinge axes or out-of-range handles; and
/// [`OrientedJoints3dError::Capacity`] for exceeded body, static, part, joint,
/// contact or substep budgets.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_bodies_with_joints_3d(
    bodies: &mut JointBodies3D<'_>,
    statics: &JointStatics3D<'_>,
    joints: &[super::OrientedJoint3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedJoints3dError> {
    step_world(
        bodies, statics, joints, None, gravity, dt, iterations, false,
    )
}

/// Continuous joint-enabled oriented body step using bounded adaptive
/// substepping; see [`step_oriented_bodies_with_joints_3d`] and the module
/// documentation for the motion bound and the substep budget.
///
/// The movement bound is re-evaluated for every substep from
/// acceleration-inclusive velocities: gravity and spring forces for the
/// substep are applied before sizing it, and velocity changes left by the
/// previous substep's contact/joint/motor/limit solve are included before the
/// next advance. A body starting at rest therefore cannot tunnel a thin wall
/// under gravity, spring or motor acceleration, and excessive acceleration
/// hits the substep budget atomically.
///
/// # Errors
/// Same validation and capacity errors as
/// [`step_oriented_bodies_with_joints_3d`], plus
/// [`OrientedJoints3dError::Capacity`] when safe CCD would require more than
/// [`MAX_SUBSTEPS_3D`] substeps (including the full-tick acceleration estimate
/// and the adaptive substep loop).
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_bodies_with_joints_3d_ccd(
    bodies: &mut JointBodies3D<'_>,
    statics: &JointStatics3D<'_>,
    joints: &[super::OrientedJoint3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedJoints3dError> {
    step_world(bodies, statics, joints, None, gravity, dt, iterations, true)
}

/// Advances jointed oriented bodies against static triangle-mesh geometry in
/// one bounded step: part-pair contacts, static-body contacts, per-part
/// triangle-mesh contacts and the rigid joints in `joints`, with friction,
/// restitution, sleeping and optional bounded adaptive CCD.
///
/// Mesh contacts use the same exact per-shape triangle manifolds, tolerances
/// and slope-sleep speed limit as the composite mesh path, and are
/// material-less (each dynamic part uses its own friction and restitution).
/// Contact candidates are queried per dynamic part with the world's
/// broad-phase margin; contacts are appended after pair contacts in part index
/// and candidate-triangle order. Jointed bodies sleep with the same
/// joint/contact island rule as the pair path, including mesh contact support in
/// the static-load probe; unjointed bodies resting on the mesh sleep with the
/// support-graph/contact-hull rule and slope-sleep limit.
///
/// This is the joint-enabled counterpart of
/// [`crate::oriented_composite_3d::step_oriented_scene_with_mesh_3d`]. The
/// joint-only entry points ([`step_oriented_bodies_with_joints_3d`] /
/// [`step_oriented_bodies_with_joints_3d_ccd`]) are unchanged and pass no mesh.
///
/// # Errors
/// Same validation and capacity errors as
/// [`step_oriented_bodies_with_joints_3d`], plus mesh contact/candidate budget
/// exhaustion and non-finite mesh contact data.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_scene_with_mesh_and_joints_3d(
    bodies: &mut JointBodies3D<'_>,
    statics: &JointStatics3D<'_>,
    mesh: &TriangleMesh3D,
    joints: &[super::OrientedJoint3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedJoints3dError> {
    step_world(
        bodies,
        statics,
        joints,
        Some(mesh),
        gravity,
        dt,
        iterations,
        false,
    )
}

/// Continuous variant of [`step_oriented_scene_with_mesh_and_joints_3d`]:
/// jointed bodies, joints and static triangle-mesh contacts share the bounded
/// adaptive-substep CCD loop. Each body's movement limit per substep is
/// `0.25 * (min_feature + 2 * body_min_feature)` (linear and rotational rim
/// displacement, including joint anchor arms), so a body crossing a thin mesh
/// triangle, wall or floor cannot skip from one side to the other without an
/// overlapping substep endpoint while an unrelated small body no longer forces
/// a large body to substep; excessive acceleration or motion still returns
/// [`OrientedJoints3dError::Capacity`] atomically.
///
/// # Errors
/// Same validation and capacity errors as
/// [`step_oriented_scene_with_mesh_and_joints_3d`], plus
/// [`OrientedJoints3dError::Capacity`] when safe CCD would require more than
/// [`MAX_SUBSTEPS_3D`] substeps.
#[allow(clippy::too_many_arguments)]
pub fn step_oriented_scene_with_mesh_and_joints_3d_ccd(
    bodies: &mut JointBodies3D<'_>,
    statics: &JointStatics3D<'_>,
    mesh: &TriangleMesh3D,
    joints: &[super::OrientedJoint3D],
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedJoints3dError> {
    step_world(
        bodies,
        statics,
        joints,
        Some(mesh),
        gravity,
        dt,
        iterations,
        true,
    )
}
