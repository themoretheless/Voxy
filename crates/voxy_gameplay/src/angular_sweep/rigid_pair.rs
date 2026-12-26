//! Two constant world-axis angular arcs on the existing advancement kernel.
use super::{AffineBox, DQuat, DVec3, PhysicsError, advance_with_enclosures, rotate_vector};
use crate::convex::AffineContact;

/// A finite affine shape attached to a rigid frame. Angular is the total world
/// angular displacement over this interval, not a torque-driven Spin trajectory.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RigidBoxMotion {
    pub origin: DVec3,
    pub displacement: DVec3,
    pub orientation: DQuat,
    pub angular: DVec3,
    pub shape: AffineBox,
}
impl RigidBoxMotion {
    fn validate(self) -> Result<(), PhysicsError> {
        if !self.origin.is_finite()
            || !self.displacement.is_finite()
            || !self.angular.is_finite()
            || !self.orientation.is_finite()
            || (self.orientation.length() - 1.).abs() > 1e-9
            || !self.shape.center.is_finite()
            || !glam::DMat3::from_cols(
                self.shape.edges[0],
                self.shape.edges[1],
                self.shape.edges[2],
            )
            .inverse()
            .is_finite()
        {
            return Err(PhysicsError::InvalidMotion);
        }
        Ok(())
    }
    fn rotation(self, time: f64) -> DQuat {
        let angle = libm::hypot(libm::hypot(self.angular.x, self.angular.y), self.angular.z);
        if angle == 0. {
            return self.orientation.normalize();
        }
        (crate::axis_rotation::dquat(self.angular / angle, angle * time) * self.orientation)
            .normalize()
    }
    pub(super) fn sample(self, time: f64) -> AffineBox {
        let q = self.rotation(time);
        AffineBox {
            center: self.origin + self.displacement * time + rotate_vector(q, self.shape.center),
            edges: self.shape.edges.map(|edge| rotate_vector(q, edge)),
        }
    }
    fn radius(self) -> f64 {
        (0..8)
            .map(|bits| {
                let vertex = self.shape.center
                    + (0..3)
                        .map(|k| self.shape.edges[k] * if bits & (1 << k) == 0 { -1. } else { 1. })
                        .sum::<DVec3>();
                libm::hypot(libm::hypot(vertex.x, vertex.y), vertex.z)
            })
            .fold(0., f64::max)
    }
}

/// Point-witnessed pair collision under translating, constant world-axis arcs.
/// Reuses conservative advancement; budgets count poses and obstacle queries.
/// A failed witness/budget is an error, never an unproved clear interval.
pub(crate) fn sweep_rigid_pair(
    first: RigidBoxMotion,
    second: RigidBoxMotion,
    steps: &mut usize,
    queries: &mut usize,
) -> Result<Option<AffineContact>, PhysicsError> {
    first.validate()?;
    second.validate()?;
    if *steps == 0 || *queries == 0 {
        return Err(PhysicsError::SweepBudget);
    }
    if first.angular == DVec3::ZERO && second.angular == DVec3::ZERO {
        *steps -= 1;
        super::query(queries)?;
        let a = first.sample(0.);
        let b = second.sample(0.);
        let contact =
            b.sweep_affine_contact(a.center, a.edges, first.displacement - second.displacement)?;
        return Ok(contact.map(|mut hit| {
            hit.point += second.displacement * hit.fraction;
            hit.tolerance +=
                8. * f64::EPSILON * (second.displacement * hit.fraction).abs().max_element();
            hit
        }));
    }
    let relative = first.origin - second.origin;
    let displacement = first.displacement - second.displacement;
    let length = |v: DVec3| libm::hypot(libm::hypot(v.x, v.y), v.z);
    let radius = first.radius();
    let separation_bound = length(relative) + length(displacement) + radius;
    let speed = (length(displacement)
        + length(first.angular) * radius
        + length(second.angular) * separation_bound)
        * (1. + 512. * f64::EPSILON);
    if !speed.is_finite() || !separation_bound.is_finite() {
        return Err(PhysicsError::InvalidMotion);
    }
    let sample = |time: f64| {
        let qa = first.rotation(time);
        let qb = second.rotation(time).conjugate();
        let center = rotate_vector(
            qb,
            relative + displacement * time + rotate_vector(qa, first.shape.center),
        );
        let edges = first
            .shape
            .edges
            .map(|edge| rotate_vector(qb, rotate_vector(qa, edge)));
        if !center.is_finite() || edges.iter().any(|e| !e.is_finite()) {
            return Err(PhysicsError::InvalidMotion);
        }
        Ok((center, edges))
    };
    let (initial, initial_edges) = sample(0.)?;
    if second
        .shape
        .penetration_affine(initial, initial_edges)
        .is_some()
    {
        return Err(PhysicsError::InitialOverlap);
    }
    let scale = separation_bound.max(second.radius()).max(1.);
    // Tighter than the witness clip tolerance, leaving room for directed gap rounding.
    let tolerance = 32. * f64::EPSILON * scale;
    let hit = advance_with_enclosures(
        &[&second.shape],
        sample,
        speed,
        radius,
        radius,
        0.,
        0.,
        steps,
        queries,
        None,
        Some(tolerance),
        None,
    )?;
    let Some(normal) = hit.normal else {
        return Ok(None);
    };
    let (center, edges) = sample(hit.fraction)?;
    let shape = AffineBox {
        center: center - second.shape.center,
        edges,
    };
    let (point, local_tolerance) = second.shape.contact_point_relative(&shape, normal)?;
    let rotation = second.rotation(hit.fraction);
    let origin = second.origin + second.displacement * hit.fraction;
    let point = origin + rotate_vector(rotation, point);
    let normal = rotate_vector(rotation, normal).normalize();
    let tolerance = local_tolerance
        + 16. * f64::EPSILON * (origin.abs().max_element() + length(point - origin));
    if !point.is_finite() || !normal.is_finite() || !tolerance.is_finite() {
        return Err(PhysicsError::ContactWitness);
    }
    Ok(Some(AffineContact {
        fraction: hit.fraction,
        normal,
        point,
        tolerance,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn motion(origin: DVec3, half: DVec3, angular: DVec3) -> RigidBoxMotion {
        RigidBoxMotion {
            origin,
            displacement: DVec3::ZERO,
            orientation: DQuat::IDENTITY,
            angular,
            shape: AffineBox {
                center: DVec3::ZERO,
                edges: [DVec3::X * half.x, DVec3::Y * half.y, DVec3::Z * half.z],
            },
        }
    }
    fn inside(shape: AffineBox, hit: AffineContact) {
        let inverse =
            glam::DMat3::from_cols(shape.edges[0], shape.edges[1], shape.edges[2]).inverse();
        let local = inverse * (hit.point - shape.center);
        for k in 0..3 {
            assert!(
                local[k].abs() <= 1. + hit.tolerance * inverse.transpose().col(k).length() * 4.,
                "{local:?} {:?}",
                hit.point
            );
        }
    }
    fn run(a: RigidBoxMotion, b: RigidBoxMotion) -> AffineContact {
        let hit = sweep_rigid_pair(a, b, &mut 10_000, &mut 10_000)
            .unwrap()
            .unwrap();
        inside(a.sample(hit.fraction), hit);
        inside(b.sample(hit.fraction), hit);
        hit
    }
    #[test]
    fn transient_rotating_contact_is_found_with_both_endpoints_clear() {
        let a = motion(
            DVec3::ZERO,
            DVec3::new(2., 0.02, 0.02),
            DVec3::Z * std::f64::consts::PI,
        );
        let b = motion(DVec3::new(0., 1.8, 0.), DVec3::splat(0.05), DVec3::ZERO);
        for time in [0., 1.] {
            let first = a.sample(time);
            let second = b.sample(time);
            assert!(
                second
                    .penetration_affine(first.center, first.edges)
                    .is_none()
            );
        }
        let hit = run(a, b);
        assert!(hit.fraction > 0.4 && hit.fraction < 0.5);
        let before = a.sample(hit.fraction - 1e-6);
        let wall = b.sample(hit.fraction);
        assert!(
            wall.penetration_affine(before.center, before.edges)
                .is_none()
        );
        let after = a.sample(hit.fraction + 1e-6);
        assert!(wall.penetration_affine(after.center, after.edges).is_some());
    }
    #[test]
    fn rotating_pair_is_covariant_and_transports_world_witness() {
        let mut a = motion(
            DVec3::ZERO,
            DVec3::new(2., 0.02, 0.02),
            DVec3::Z * std::f64::consts::PI,
        );
        let mut b = motion(
            DVec3::new(0., 1.8, 0.),
            DVec3::splat(0.05),
            -DVec3::Z * std::f64::consts::PI,
        );
        a.displacement = DVec3::new(0.1, 0.2, 0.);
        b.displacement = a.displacement;
        let base = run(a, b);
        let basis = DQuat::from_euler(glam::EulerRot::XYZ, 0.3, -0.6, 0.2);
        let offset = DVec3::new(1000., -400., 20.);
        for m in [&mut a, &mut b] {
            m.origin = offset + basis * m.origin;
            m.displacement = basis * m.displacement;
            m.angular = basis * m.angular;
            m.orientation = basis;
        }
        let reframed = run(a, b);
        assert!((reframed.fraction - base.fraction).abs() < 1e-10);
        assert!((reframed.point - (offset + basis * base.point)).length() < 1e-9);
        assert!((reframed.normal - basis * base.normal).length() < 1e-10);
    }
    #[test]
    fn translated_zero_arc_matches_exact_sweep_and_budget_errors_are_explicit() {
        let mut a = motion(DVec3::new(-3., 0.5, 0.), DVec3::splat(0.5), DVec3::ZERO);
        let mut b = motion(DVec3::ZERO, DVec3::ONE, DVec3::ZERO);
        a.displacement = DVec3::X * 4.;
        b.displacement = DVec3::X;
        let hit = run(a, b);
        assert!((hit.fraction - 0.5).abs() < 1e-12);
        assert!((hit.point - DVec3::new(-0.5, 0.5, 0.)).length() < 1e-12);
        assert_eq!(
            sweep_rigid_pair(a, b, &mut 0, &mut 10).unwrap_err(),
            PhysicsError::SweepBudget
        );
        a.angular = DVec3::Z * std::f64::consts::PI;
        assert_eq!(
            sweep_rigid_pair(a, b, &mut 1, &mut 1).unwrap_err(),
            PhysicsError::SweepBudget
        );
        a.angular = DVec3::splat(f64::NAN);
        assert_eq!(
            sweep_rigid_pair(a, b, &mut 100, &mut 100).unwrap_err(),
            PhysicsError::InvalidMotion
        );
    }
}

/// A safe nominal prefix under the supplied Spin model-error envelope.
/// Some(normal) denotes possible contact, not a point-witnessed physical impact.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SpinPathHit {
    pub feature: Option<crate::convex::AxisFeature>,
    pub time_s: f64,
    pub normal: Option<DVec3>,
    pub model_error_m: f64,
    /// Floating nominal gap budget emitted by this exact advancement query.
    /// Separate from the true-orbit model error.
    pub nominal_tolerance_m: f64,
}
/// Shape is attached to the principal Spin frame around the center of mass.
/// Translation is constant velocity here; no implicit COM/pivot substitution.
#[allow(dead_code)]
pub(crate) fn sweep_spin_path_static(
    path: &physics::spin_path::SpinPath,
    origin: DVec3,
    velocity: DVec3,
    shape: AffineBox,
    obstacles: &[AffineBox],
    steps: &mut usize,
    queries: &mut usize,
) -> Result<SpinPathHit, PhysicsError> {
    let candidates: Vec<_> = obstacles.iter().collect();
    let mut error = 0.;
    for segment in path.segments() {
        let duration = segment.arc.duration();
        let motion = RigidBoxMotion {
            origin: origin + velocity * segment.start_s,
            displacement: velocity * duration,
            orientation: DQuat::from_array(segment.arc.start().orientation),
            angular: DVec3::from_array(segment.arc.angular_velocity()) * duration,
            shape,
        };
        motion.validate()?;
        for obstacle in obstacles {
            if !obstacle.center.is_finite()
                || !glam::DMat3::from_cols(obstacle.edges[0], obstacle.edges[1], obstacle.edges[2])
                    .inverse()
                    .is_finite()
            {
                return Err(PhysicsError::InvalidMotion);
            }
        }
        let radius = motion.radius();
        error = (radius * segment.model_angular_error_rad).next_up();
        let speed = motion.displacement.length() + motion.angular.length() * radius;
        if !error.is_finite() || !speed.is_finite() {
            return Err(PhysicsError::InvalidMotion);
        }
        let hit = advance_with_enclosures(
            &candidates,
            |time| {
                let pose = motion.sample(time);
                Ok((pose.center, pose.edges))
            },
            speed,
            radius,
            radius,
            0.,
            error,
            steps,
            queries,
            None,
            None,
            None,
        )?;
        if let Some(normal) = hit.normal {
            return Ok(SpinPathHit {
                feature: hit.feature,
                time_s: segment.start_s + duration * hit.fraction,
                normal: Some(normal),
                model_error_m: error,
                nominal_tolerance_m: 0.,
            });
        }
    }
    Ok(SpinPathHit {
        feature: None,
        time_s: path.duration(),
        normal: None,
        model_error_m: error,
        nominal_tolerance_m: 0.,
    })
}

/// Sweep the admitted cubic COM path and `SpinPath` together. A returned normal
/// still means possible contact under a floating model envelope, not an impact.
#[allow(dead_code)]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub(crate) fn sweep_rigid_motion_static(
    path: &physics::rigid_motion::RigidMotion,
    shape: AffineBox,
    obstacles: &[AffineBox],
    steps: &mut usize,
    queries: &mut usize,
) -> Result<SpinPathHit, PhysicsError> {
    let initial = path.initial();
    let orientation = initial
        .spin
        .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
    let template = RigidBoxMotion {
        origin: DVec3::from_array(initial.motion.position),
        displacement: DVec3::ZERO,
        orientation,
        angular: DVec3::ZERO,
        shape,
    };
    template.validate()?;
    for obstacle in obstacles {
        RigidBoxMotion {
            origin: DVec3::ZERO,
            shape: *obstacle,
            ..template
        }
        .validate()?;
    }
    let candidates: Vec<_> = obstacles.iter().collect();
    let radius = template.radius();
    let count = path
        .rotation()
        .map_or(1, |rotation| rotation.segments().len());
    let mut error = 0.;
    for index in 0..count {
        let (start, end, angular_speed, angular_error) =
            path.rotation()
                .map_or((0., path.duration(), 0., 0.), |rotation| {
                    let segment = rotation.segments()[index];
                    (
                        segment.start_s,
                        segment.end_s,
                        DVec3::from_array(segment.arc.angular_velocity()).length(),
                        segment.model_angular_error_rad,
                    )
                });
        let first = path
            .sample(start)
            .map_err(|_| PhysicsError::InvalidMotion)?;
        let last = path.sample(end).map_err(|_| PhysicsError::InvalidMotion)?;
        let duration = end - start;
        let linear_speed = path
            .velocity_controls(start, end)
            .map_err(|_| PhysicsError::InvalidMotion)?
            .into_iter()
            .map(|v| DVec3::from_array(v).length())
            .fold(0., f64::max);
        let speed = (linear_speed + angular_speed * radius) * duration;
        let coordinate_scale = DVec3::from_array(first.motion.position)
            .abs()
            .max_element()
            .max(DVec3::from_array(last.motion.position).abs().max_element())
            + linear_speed * duration
            + radius
            + 1.;
        error = (radius * angular_error + 64. * f64::EPSILON * coordinate_scale).next_up();
        if !speed.is_finite() || !error.is_finite() {
            return Err(PhysicsError::InvalidMotion);
        }
        let hit = advance_with_enclosures(
            &candidates,
            |fraction| {
                let state = path
                    .sample(if fraction == 1. {
                        end
                    } else {
                        duration.mul_add(fraction, start).clamp(start, end)
                    })
                    .map_err(|_| PhysicsError::InvalidMotion)?;
                let rotation = state
                    .spin
                    .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
                Ok((
                    DVec3::from_array(state.motion.position) + rotation * shape.center,
                    shape.edges.map(|edge| rotation * edge),
                ))
            },
            speed,
            radius,
            radius,
            0.,
            error,
            steps,
            queries,
            None,
            None,
            None,
        )?;
        if let Some(normal) = hit.normal {
            return Ok(SpinPathHit {
                feature: hit.feature,
                time_s: duration.mul_add(hit.fraction, start),
                normal: Some(normal),
                model_error_m: error,
                nominal_tolerance_m: 0.,
            });
        }
    }
    Ok(SpinPathHit {
        feature: None,
        time_s: path.duration(),
        normal: None,
        model_error_m: error,
        nominal_tolerance_m: 0.,
    })
}

/// Reciprocal prepared trajectories. Shapes use their own principal COM frames.
/// Returns only a possible-contact prefix, with the normal in world coordinates.
#[allow(dead_code)]
pub(crate) fn sweep_rigid_motions(
    first: &physics::rigid_motion::RigidMotion,
    first_shape: AffineBox,
    second: &physics::rigid_motion::RigidMotion,
    second_shape: AffineBox,
    steps: &mut usize,
    queries: &mut usize,
) -> Result<SpinPathHit, PhysicsError> {
    sweep_rigid_motions_impl(
        first,
        first_shape,
        second,
        second_shape,
        steps,
        queries,
        false,
        0.,
        0.,
    )
}

#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn sweep_rigid_motions_impl(
    first: &physics::rigid_motion::RigidMotion,
    first_shape: AffineBox,
    second: &physics::rigid_motion::RigidMotion,
    second_shape: AffineBox,
    steps: &mut usize,
    queries: &mut usize,
    nominal_contact: bool,
    from_s: f64,
    initial_overlap_limit: f64,
) -> Result<SpinPathHit, PhysicsError> {
    if first.duration() != second.duration() {
        return Err(PhysicsError::InvalidMotion);
    }
    let radius = |path: &physics::rigid_motion::RigidMotion, shape| {
        let body = path.initial();
        let motion = RigidBoxMotion {
            origin: DVec3::from_array(body.motion.position),
            displacement: DVec3::ZERO,
            angular: DVec3::ZERO,
            orientation: body
                .spin
                .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation)),
            shape,
        };
        motion.validate()?;
        Ok::<_, PhysicsError>(motion.radius())
    };
    let ra = radius(first, first_shape)?;
    let rb = radius(second, second_shape)?;
    let mut initial_overlap_depth: f64 = 0.;
    if nominal_contact && (from_s == 0. || initial_overlap_limit > 0.) {
        let a = first
            .sample(from_s)
            .map_err(|_| PhysicsError::InvalidMotion)?;
        let b = second
            .sample(from_s)
            .map_err(|_| PhysicsError::InvalidMotion)?;
        let qa = a
            .spin
            .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
        let qb = b
            .spin
            .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation))
            .conjugate();
        let center = qb
            * (DVec3::from_array(a.motion.position) - DVec3::from_array(b.motion.position)
                + qa * first_shape.center);
        let edges = first_shape.edges.map(|e| qb * (qa * e));
        if let Some((_, depth)) = second_shape.affine_overlap(center, edges) {
            if depth > initial_overlap_limit {
                return Err(PhysicsError::InitialOverlap);
            }
            initial_overlap_depth = depth;
        }
    }
    let mut knots = vec![0., first.duration()];
    for path in [first, second] {
        if let Some(rotation) = path.rotation() {
            knots.extend(rotation.segments().iter().map(|s| s.end_s));
        }
    }
    knots.sort_by(f64::total_cmp);
    knots.dedup();
    let angular = |path: &physics::rigid_motion::RigidMotion, start: f64| {
        path.rotation().map_or((DVec3::ZERO, 0.), |rotation| {
            let index = rotation.segments().partition_point(|s| s.end_s <= start);
            let segment = rotation.segments()[index];
            (
                DVec3::from_array(segment.arc.angular_velocity()),
                segment.model_angular_error_rad,
            )
        })
    };
    let sample = |path: &physics::rigid_motion::RigidMotion, time| {
        path.sample(time).map_err(|_| PhysicsError::InvalidMotion)
    };
    let mut error = 0.;
    for interval in knots.windows(2) {
        let (start, end) = (interval[0].max(from_s), interval[1]);
        if end <= start {
            continue;
        }
        let dt = end - start;
        let a = sample(first, start)?;
        let b = sample(second, start)?;
        let ae = sample(first, end)?;
        let be = sample(second, end)?;
        let relative = DVec3::from_array(a.motion.position) - DVec3::from_array(b.motion.position);
        let controls_a = first
            .velocity_controls(start, end)
            .map_err(|_| PhysicsError::InvalidMotion)?;
        let controls_b = second
            .velocity_controls(start, end)
            .map_err(|_| PhysicsError::InvalidMotion)?;
        let linear = controls_a
            .iter()
            .zip(&controls_b)
            .map(|(a, b)| (DVec3::from_array(*a) - DVec3::from_array(*b)).length())
            .fold(0., f64::max);
        let (omega_a, ea) = angular(first, start);
        let (omega_b, eb) = angular(second, start);
        let wa = omega_a.length();
        let wb = omega_b.length();
        let separation = relative.length() + linear * dt + ra;
        let speed = (linear + wa * ra + wb * separation) * dt;
        let coordinates = [a, b, ae, be]
            .iter()
            .map(|body| DVec3::from_array(body.motion.position).abs().max_element())
            .fold(0., f64::max);
        error = (ra * ea + rb * eb + 64. * f64::EPSILON * (coordinates + separation + rb + 1.))
            .next_up();
        if !speed.is_finite() || !error.is_finite() {
            return Err(PhysicsError::InvalidMotion);
        }
        let absolute_motion = controls_a
            .iter()
            .chain(&controls_b)
            .map(|v| DVec3::from_array(*v).length())
            .fold(0., f64::max)
            * dt;
        // A fixed world-axis gap can cover an entire nominal arc even when
        // its initial gap is below the advancement contact tolerance. Retain
        // small physical velocities/spins; never clamp them to rest.
        // Match this query's nominal-trajectory contract: model residuals
        // stay in model_error_m, separate from nominal pose evaluation.
        let excursion = ((linear + wa * ra + wb * rb) * (1. + 512. * f64::EPSILON) * dt
            + 64. * f64::EPSILON * (coordinates + absolute_motion + relative.length() + ra + rb))
            .next_up();
        if nominal_contact && excursion.is_finite() {
            let qa = a
                .spin
                .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
            let qb = b
                .spin
                .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
            let dilation = (excursion
                + 2. * ra * (qa.length_squared() - 1.).abs()
                + 2. * rb * (qb.length_squared() - 1.).abs())
            .next_up();
            let moving = AffineBox {
                center: DVec3::from_array(a.motion.position) + qa * first_shape.center,
                edges: first_shape.edges.map(|edge| qa * edge),
            };
            let obstacle = AffineBox {
                center: DVec3::from_array(b.motion.position) + qb * second_shape.center,
                edges: second_shape.edges.map(|edge| qb * edge),
            };
            let mut covered = false;
            super::query(queries)?;
            for (coordinate, axis) in [DVec3::X, DVec3::Y, DVec3::Z].into_iter().enumerate() {
                // A transverse translation cannot change a fixed projection.
                // Require exact zero coefficients for both bodies independently.
                let fixed_projection = a.spin.is_none()
                    && b.spin.is_none()
                    && [first, second].into_iter().all(|path| {
                        path.initial().motion.velocity[coordinate] == 0.
                            && path.acceleration()[coordinate] == 0.
                            && path.jerk()[coordinate] == 0.
                    });
                if super::gap::lower(moving.center, moving.edges, &obstacle, axis, dilation)? > 0.
                    || fixed_projection
                        && super::exact_gap::sign(
                            relative + first_shape.center,
                            first_shape.edges,
                            &second_shape,
                            axis,
                        )? >= 0
                {
                    covered = true;
                    break;
                }
            }
            if covered {
                continue;
            }
        }
        let nominal_tolerance = if nominal_contact {
            32. * f64::EPSILON * (separation + rb + 1.)
        } else {
            0.
        };
        // Retain a rounding allowance for differencing the sampled positions.
        // If it does not fit inside the existing nominal contact tolerance,
        // use the ordinary advancement path.
        let reserve =
            (8. * f64::EPSILON * (coordinates + absolute_motion + separation + rb)).next_up();
        let acceleration = |time| {
            let a = first.acceleration_at(time).ok()?;
            let b = second.acceleration_at(time).ok()?;
            Some((DVec3::from_array(a) - DVec3::from_array(b)).length())
        };
        let acceleration_bound = acceleration(start)
            .zip(acceleration(end))
            .map_or(f64::INFINITY, |(a, b)| a.max(b));
        let derivative_guard = 256. * f64::EPSILON * (1. + linear + wb * separation);
        let curvature = ((acceleration_bound + 2. * wb * linear + wb * wb * separation)
            * (1. + 256. * f64::EPSILON)
            + derivative_guard)
            .next_up();
        let vertex_guard = 32. * f64::EPSILON * ra;
        let rotating_step = |fraction: f64, axis: DVec3, gap: f64| {
            let time = dt.mul_add(fraction, start).clamp(start, end);
            let (Ok(a), Ok(b)) = (sample(first, time), sample(second, time)) else {
                return fraction;
            };
            let Some(spin) = b.spin else {
                return fraction;
            };
            let qb = DQuat::from_array(spin.orientation);
            if (qb.length_squared() - 1.).abs() > 64. * f64::EPSILON {
                return fraction;
            }
            let normal = qb * axis.normalize();
            let relative =
                DVec3::from_array(a.motion.position) - DVec3::from_array(b.motion.position);
            let velocity =
                DVec3::from_array(a.motion.velocity) - DVec3::from_array(b.motion.velocity);
            let center_velocity = velocity - omega_b.cross(relative + first_shape.center);
            let edges = first_shape.edges;
            let edge_projections = edges.map(|edge| normal.dot(edge));
            let edge_velocities = edges.map(|edge| -normal.dot(omega_b.cross(edge)));

            // The SAT gap bounds the least separated vertex. Each other
            // vertex can use its own signed projection slack and derivative.
            // The relative-frame second derivative is bounded on this arc.
            let mut prefix = ((1. - fraction) * dt).next_down();
            for corner in 0..8 {
                let mut slack = 0.;
                let mut derivative = normal.dot(center_velocity);
                for k in 0..3 {
                    let sign = if corner & (1 << k) == 0 { -1. } else { 1. };
                    slack += edge_projections[k].abs() + sign * edge_projections[k];
                    derivative += sign * edge_velocities[k];
                }
                let available = (0.8 * (gap + slack - reserve - vertex_guard)).next_down();
                if !available.is_finite() || available <= 0. {
                    return fraction;
                }
                let closing = (derivative_guard - derivative).max(0.);
                let denominator =
                    closing + libm::hypot(closing, (2. * curvature * available).sqrt());
                if !denominator.is_finite() || denominator <= 0. {
                    return fraction;
                }
                prefix = prefix.min((2. * available / denominator).next_down());
            }
            (fraction + (prefix / dt).next_down())
                .next_down()
                .clamp(fraction, 1.)
        };
        // A fixed obstacle frame allows a projected polynomial translation
        // bound plus the first shape's angular travel on this arc. A small
        // spin is still charged even when the linear motion is transverse.
        let first_rotates = a.spin.is_some() && b.spin.is_none();
        let spin_travel = if first_rotates && omega_a != DVec3::ZERO {
            ((omega_a.abs().element_sum() * dt).next_up() * ra * (1. + 512. * f64::EPSILON))
                .next_up()
        } else {
            0.
        };
        let mut reserve = reserve;
        let mut project = a.spin.is_none();
        if first_rotates && let Some(spin) = a.spin {
            let q = DQuat::from_array(spin.orientation);
            let drift = (q.length_squared() - 1.).abs();
            project = drift <= 64. * f64::EPSILON;
            if omega_a != DVec3::ZERO || q != DQuat::IDENTITY {
                reserve = (reserve + vertex_guard + 2. * drift * ra).next_up();
            }
        }
        let projected = (nominal_contact && project && reserve < nominal_tolerance).then_some(
            super::ProjectedAdvance {
                first,
                second,
                duration: dt,
                reserve,
                spin_travel,
                rotating_step: b
                    .spin
                    .is_some()
                    .then_some(&rotating_step as &dyn Fn(f64, DVec3, f64) -> f64),
            },
        );
        let hit = advance_with_enclosures(
            &[&second_shape],
            |fraction| {
                let time = if fraction == 1. {
                    end
                } else {
                    dt.mul_add(fraction, start).clamp(start, end)
                };
                let a = sample(first, time)?;
                let b = sample(second, time)?;
                let qa = a
                    .spin
                    .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
                let qb = b
                    .spin
                    .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation))
                    .conjugate();
                let relative =
                    DVec3::from_array(a.motion.position) - DVec3::from_array(b.motion.position);
                Ok((
                    qb * (relative + qa * first_shape.center),
                    first_shape.edges.map(|e| qb * (qa * e)),
                ))
            },
            speed,
            ra,
            separation,
            0.,
            if nominal_contact { 0. } else { error },
            steps,
            queries,
            None,
            if nominal_contact {
                Some(nominal_tolerance)
            } else {
                None
            },
            projected,
        )?;
        if let Some(normal) = hit.normal {
            let time = dt.mul_add(hit.fraction, start).clamp(start, end);
            let b = sample(second, time)?;
            let qb = b
                .spin
                .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
            return Ok(SpinPathHit {
                feature: hit.feature,
                time_s: time,
                normal: Some(qb * normal),
                model_error_m: error,
                nominal_tolerance_m: if time == from_s {
                    nominal_tolerance.max(initial_overlap_depth)
                } else {
                    nominal_tolerance
                },
            });
        }
    }
    Ok(SpinPathHit {
        feature: None,
        time_s: first.duration(),
        normal: None,
        model_error_m: error,
        nominal_tolerance_m: 0.,
    })
}

/// Geometric contact on the admitted numerical trajectory. Model orbit error
/// remains explicit; this is not a certified contact on the exact physical orbit.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub(crate) struct RigidTrajectoryContact {
    pub feature: crate::convex::AxisFeature,
    pub time_s: f64,
    pub point: DVec3,
    pub normal: DVec3,
    pub tolerance_m: f64,
    pub model_error_m: f64,
    pub first: physics::contact::ContactBody,
    pub second: physics::contact::ContactBody,
}

pub(crate) fn sweep_nominal_rigid_contact(
    first: &physics::rigid_motion::RigidMotion,
    first_shape: AffineBox,
    second: &physics::rigid_motion::RigidMotion,
    second_shape: AffineBox,
    steps: &mut usize,
    queries: &mut usize,
) -> Result<Option<RigidTrajectoryContact>, PhysicsError> {
    sweep_nominal_rigid_contact_with_overlap_limit(
        first,
        first_shape,
        second,
        second_shape,
        steps,
        queries,
        0.,
    )
}

/// Resume a previously admitted shape pair with a bounded initial overlap.
/// Recheck the depth after each certified non-worsening prefix. An event
/// found later by free advancement still uses the ordinary tolerance.
pub(crate) fn sweep_nominal_rigid_contact_with_overlap_limit(
    first: &physics::rigid_motion::RigidMotion,
    first_shape: AffineBox,
    second: &physics::rigid_motion::RigidMotion,
    second_shape: AffineBox,
    steps: &mut usize,
    queries: &mut usize,
    initial_overlap_limit: f64,
) -> Result<Option<RigidTrajectoryContact>, PhysicsError> {
    if !initial_overlap_limit.is_finite() || initial_overlap_limit < 0. {
        return Err(PhysicsError::InvalidMotion);
    }
    let mut from_s = 0.;
    let mut overlap_limit = initial_overlap_limit;
    loop {
        let hit = sweep_rigid_motions_impl(
            first,
            first_shape,
            second,
            second_shape,
            steps,
            queries,
            true,
            from_s,
            overlap_limit,
        )?;
        let Some(normal) = hit.normal else {
            return Ok(None);
        };
        let a = first
            .sample(hit.time_s)
            .map_err(|_| PhysicsError::InvalidMotion)?;
        let b = second
            .sample(hit.time_s)
            .map_err(|_| PhysicsError::InvalidMotion)?;
        let qa = a
            .spin
            .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
        let qb = b
            .spin
            .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
        let relative = qb.conjugate()
            * (DVec3::from_array(a.motion.position) - DVec3::from_array(b.motion.position)
                + qa * first_shape.center)
            - second_shape.center;
        let local = AffineBox {
            center: relative,
            edges: first_shape.edges.map(|e| qb.conjugate() * (qa * e)),
        };
        let (point, tolerance) = second_shape.contact_point_relative_with_error(
            &local,
            qb.conjugate() * normal,
            hit.nominal_tolerance_m,
        )?;
        // The clipping kernel already restores the template center.
        let point = DVec3::from_array(b.motion.position) + qb * point;
        let tolerance_m = tolerance + 16. * f64::EPSILON * (point.abs().max_element() + 1.);
        if !point.is_finite() || !tolerance_m.is_finite() {
            return Err(PhysicsError::ContactWitness);
        }
        let velocity = DVec3::from_array(
            a.point_velocity(point.to_array())
                .map_err(|_| PhysicsError::Solver)?,
        ) - DVec3::from_array(
            b.point_velocity(point.to_array())
                .map_err(|_| PhysicsError::Solver)?,
        );
        let normal_speed = velocity.dot(normal);
        if normal_speed >= 0. {
            if hit.time_s >= first.duration() {
                return Ok(None);
            }
            super::query(queries)?;
            let allowed_overlap = hit.time_s == from_s && overlap_limit > 0.;
            if hit.time_s > from_s {
                overlap_limit = 0.;
            }
            let turnaround = if allowed_overlap {
                separation_turnaround(first, second, point, normal, hit.time_s, normal_speed)?
            } else {
                None
            };
            from_s = match turnaround {
                Some(time) => time,
                None => separating_prefix(first, first_shape, second, normal, hit.time_s)?,
            };
            if from_s >= first.duration() {
                return Ok(None);
            }
            continue;
        }
        return Ok(Some(RigidTrajectoryContact {
            feature: hit.feature.ok_or(PhysicsError::ContactWitness)?,
            time_s: hit.time_s,
            point,
            normal,
            tolerance_m,
            model_error_m: hit.model_error_m,
            first: a,
            second: b,
        }));
    }
}

/// Instant just past the turnaround of a pair that separates at `time` and is
/// pulled back together. Inside an allowed overlap the pair stays in nominal
/// contact after every separating prefix, and the prefix only converges on the
/// turnaround; the closing rate of the same contact point estimates it instead.
/// `None` when the pair is not closing.
fn separation_turnaround(
    first: &physics::rigid_motion::RigidMotion,
    second: &physics::rigid_motion::RigidMotion,
    point: DVec3,
    normal: DVec3,
    time: f64,
    normal_speed: f64,
) -> Result<Option<f64>, PhysicsError> {
    let probe_s = (first.duration() - time) * 1e-6;
    let later = time + probe_s;
    if probe_s <= 0. || later >= first.duration() {
        return Ok(None);
    }
    let velocity = |path: &physics::rigid_motion::RigidMotion| {
        path.sample(later)
            .map_err(|_| PhysicsError::InvalidMotion)?
            .point_velocity(point.to_array())
            .map(DVec3::from_array)
            .map_err(|_| PhysicsError::Solver)
    };
    let (va, vb) = (velocity(first)?, velocity(second)?);
    let rate = ((va - vb).dot(normal) - normal_speed) / probe_s;
    // The restart must see a closing speed above velocity roundoff.
    let roundoff = 64. * f64::EPSILON * (va.length() + vb.length() + 1.);
    let turnaround = time - 1.01 * (normal_speed + roundoff) / rate;
    Ok((rate < 0. && turnaround.is_finite() && turnaround > time).then_some(turnaround))
}

/// Monotone gap prefix along the second body's rotating supporting plane.
/// Uses a floating derivative/curvature bound on nominal constant-axis arcs.
/// Unresolved resting/edge cases fail explicitly instead of inventing clearance.
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn separating_prefix(
    first: &physics::rigid_motion::RigidMotion,
    shape: AffineBox,
    second: &physics::rigid_motion::RigidMotion,
    normal: DVec3,
    time: f64,
) -> Result<f64, PhysicsError> {
    let arc = |path: &physics::rigid_motion::RigidMotion| {
        path.rotation()
            .map_or((DVec3::ZERO, path.duration()), |rotation| {
                let i = rotation.segments().partition_point(|s| s.end_s <= time);
                let segment = rotation.segments()[i];
                (
                    DVec3::from_array(segment.arc.angular_velocity()),
                    segment.end_s,
                )
            })
    };
    let (wa, ea) = arc(first);
    let (wb, eb) = arc(second);
    let end = ea.min(eb);
    let horizon = end - time;
    let a = first
        .sample(time)
        .map_err(|_| PhysicsError::InvalidMotion)?;
    let b = second
        .sample(time)
        .map_err(|_| PhysicsError::InvalidMotion)?;
    let qa = a
        .spin
        .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
    let qb = b
        .spin
        .map_or(DQuat::IDENTITY, |s| DQuat::from_array(s.orientation));
    if (qa.length_squared() - 1.).abs() > 64. * f64::EPSILON
        || (qb.length_squared() - 1.).abs() > 64. * f64::EPSILON
    {
        return Err(PhysicsError::SweepBudget);
    }
    let relative = DVec3::from_array(a.motion.position) - DVec3::from_array(b.motion.position);
    let velocity = DVec3::from_array(a.motion.velocity) - DVec3::from_array(b.motion.velocity);
    let acceleration = DVec3::from_array(
        first
            .acceleration_at(time)
            .map_err(|_| PhysicsError::InvalidMotion)?,
    ) - DVec3::from_array(
        second
            .acceleration_at(time)
            .map_err(|_| PhysicsError::InvalidMotion)?,
    );
    let acceleration_end = DVec3::from_array(
        first
            .acceleration_at(end)
            .map_err(|_| PhysicsError::InvalidMotion)?,
    ) - DVec3::from_array(
        second
            .acceleration_at(end)
            .map_err(|_| PhysicsError::InvalidMotion)?,
    );
    let controls_a = first
        .velocity_controls(time, end)
        .map_err(|_| PhysicsError::InvalidMotion)?;
    let controls_b = second
        .velocity_controls(time, end)
        .map_err(|_| PhysicsError::InvalidMotion)?;
    let relative_controls = std::array::from_fn::<_, 3, _>(|k| {
        DVec3::from_array(controls_a[k]) - DVec3::from_array(controls_b[k])
    });
    if wa == DVec3::ZERO && wb == DVec3::ZERO {
        // A fixed supporting plane remains nonpenetrating under nonclosing
        // linear/quadratic normal motion, even while the patch slides sideways.
        if relative_controls.iter().all(|v| v.dot(normal) >= 0.) {
            return Ok(end);
        }
    }
    let center = qa * shape.center;
    let edges = shape.edges.map(|e| qa * e);
    let derivative = normal.dot(velocity - wb.cross(relative) + (wa - wb).cross(center))
        - edges
            .iter()
            .map(|e| normal.dot((wa - wb).cross(*e)).abs())
            .sum::<f64>();
    let radius = shape.center.length() + shape.edges.iter().map(|e| e.length()).sum::<f64>();
    if b.spin.is_none()
        && wa != DVec3::ZERO
        && wb == DVec3::ZERO
        && super::gap::opening_arc(
            first,
            second,
            normal,
            wa,
            AffineBox { center, edges },
            time,
            end,
        )
        .unwrap_or(false)
    {
        return Ok(end);
    }
    let velocity_max = relative_controls
        .iter()
        .map(|v| v.length())
        .fold(0., f64::max);
    let separation = relative.length() + velocity_max * horizon;
    let curvature = acceleration.length().max(acceleration_end.length())
        + 2. * wb.length() * velocity_max
        + wb.length_squared() * separation
        + (wa.length() + wb.length()).powi(2) * radius;
    let guard = 256.
        * f64::EPSILON
        * (1. + velocity_max + wa.length() * radius + wb.length() * (separation + radius));
    let lower = derivative - guard;
    let bound = curvature * (1. + 256. * f64::EPSILON) + guard;
    if !lower.is_finite() || !bound.is_finite() || bound <= 0. {
        return Err(PhysicsError::SweepBudget);
    }
    let prefix = if lower > 0. {
        horizon.min(lower / bound)
    } else {
        let projection = edges.map(|edge| normal.dot(edge));
        let rates = edges.map(|edge| normal.dot((wa - wb).cross(edge)));
        let center_rate = normal.dot(velocity - wb.cross(relative) + (wa - wb).cross(center));
        let mut prefix = horizon;
        for corner in 0..8 {
            let mut slack = 0.;
            let mut rate = center_rate;
            for k in 0..3 {
                let sign = if corner & (1 << k) == 0 { -1. } else { 1. };
                slack += projection[k].abs() + sign * projection[k];
                rate += sign * rates[k];
            }
            let slack = (slack - 64. * f64::EPSILON * radius).max(0.);
            let rate = rate - guard;
            let root = libm::hypot(rate, (2. * bound * slack).sqrt());
            // Allow an opening corner to reach its initial gap again. Other
            // corners may use their initial slack to the supporting plane.
            let span = if rate > 0. {
                (rate + root) / bound
            } else if slack > 0. {
                2. * slack / (root - rate)
            } else {
                0.
            };
            prefix = prefix.min((0.8 * span).next_down());
        }
        prefix
    };
    let next = (time + prefix).min(end);
    if next <= time {
        return Err(PhysicsError::SweepBudget);
    }
    Ok(next)
}

#[cfg(test)]
mod spin_bridge_tests {
    use super::*;
    use physics::{rotation::Spin, spin_path::Config};
    #[test]
    fn initial_overlap_witness_uses_the_pair_allowance() {
        use physics::{contact::ContactBody, gravity::Body};
        let config = Config {
            max_angular_error_rad: 1e-6,
            min_step_s: 1e-9,
            max_arcs: 10000,
            max_trials: 30000,
        };
        let first = ContactBody {
            motion: Body {
                mass: 1.0,
                position: [
                    0.31987325525638133,
                    -0.002133468879398942,
                    -6.95069063585106e-9,
                ],
                velocity: [
                    3.736107144558178,
                    -0.20459388899428854,
                    -6.948564037258482e-5,
                ],
            },
            spin: None,
        }
        .prepare_motion([0., -9.81, 0.], [0.; 3], 1e-4, config)
        .unwrap();
        let second = ContactBody {
            motion: Body {
                mass: 2.0,
                position: [
                    0.4073763821162012,
                    -0.002133468879398942,
                    0.025000003847874274,
                ],
                velocity: [
                    3.7569464277209113,
                    -0.20459388899428851,
                    3.474282018629241e-5,
                ],
            },
            spin: Some(Spin {
                orientation: [
                    -7.954550411720972e-24,
                    -0.005001449024665575,
                    2.9313323944114574e-21,
                    0.9999874926756103,
                ],
                angular_momentum: [
                    -1.950199050585431e-21,
                    -0.1736067706154807,
                    2.9975832196336307e-19,
                ],
                inertia: [
                    0.005208333333333335,
                    0.005208333333333335,
                    0.005208333333333335,
                ],
            }),
        }
        .prepare_motion([0., -19.62, 0.], [0.; 3], 1e-4, config)
        .unwrap();
        let shape = |half| AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * half, DVec3::Y * half, DVec3::Z * half],
        };
        let sweep = |allowance| {
            sweep_nominal_rigid_contact_with_overlap_limit(
                &first,
                shape(0.025),
                &second,
                shape(0.0625),
                &mut 4096,
                &mut 4096,
                allowance,
            )
        };
        assert_eq!(sweep(0.).unwrap_err(), PhysicsError::InitialOverlap);
        assert_eq!(sweep(1e-13).unwrap_err(), PhysicsError::InitialOverlap);
        let normal = DQuat::from_array(second.initial().spin.unwrap().orientation) * -DVec3::X;
        let prefix = separating_prefix(&first, shape(0.025), &second, normal, 0.).unwrap();
        assert!(prefix > 0. && prefix < 1e-4);
        assert!(matches!(sweep(8.56e-12), Ok(Some(hit)) if (prefix..1e-4).contains(&hit.time_s)));

        // On the same geometry a genuinely closing initial witness is usable.
        let mut incoming = first.initial();
        incoming.motion.velocity[0] += 1.;
        let incoming = incoming
            .prepare_motion([0., -9.81, 0.], [0.; 3], 1e-4, config)
            .unwrap();
        let hit = sweep_nominal_rigid_contact_with_overlap_limit(
            &incoming,
            shape(0.025),
            &second,
            shape(0.0625),
            &mut 4096,
            &mut 4096,
            8.56e-12,
        )
        .unwrap()
        .unwrap();
        assert_eq!(hit.time_s, 0.);
        assert!(hit.tolerance_m < 8.56e-12);
        assert!(hit.normal.x < -0.99);
    }
    #[test]
    fn near_tangent_opening_checks_every_corner_and_the_whole_arc() {
        let config = Config {
            max_angular_error_rad: 1e-5,
            min_step_s: 1e-9,
            max_arcs: 100,
            max_trials: 300,
        };
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 0.25, DVec3::Y * 0.25, DVec3::Z * 0.25],
        };
        let mut body = physics::contact::ContactBody {
            motion: physics::gravity::Body {
                mass: 1.,
                position: [0.; 3],
                velocity: [0.; 3],
            },
            spin: None,
        };
        let dt = 0.01;
        let fixed = body.prepare_motion([0.; 3], [0.; 3], dt, config).unwrap();
        body.motion.position = [0., 0., 0.5];
        body.motion.velocity = [0.2, 0., 2.1e-15];
        body.spin = Some(Spin {
            orientation: DQuat::IDENTITY.to_array(),
            angular_momentum: [-8e-15, 0., 0.],
            inertia: [1.; 3],
        });
        let check = |body: physics::contact::ContactBody, az| {
            let path = body
                .prepare_motion([0., 0., az], [0.; 3], dt, config)
                .unwrap();
            super::super::gap::opening_arc(
                &path,
                &fixed,
                DVec3::Z,
                DVec3::new(-8e-15, 0., 0.),
                shape,
                0.,
                dt,
            )
            .unwrap()
        };
        assert!(check(body, 0.));
        assert!(!check(body, -1e-12));
        body.motion.velocity[2] = 1.9e-15;
        assert!(!check(body, 0.));
        body.motion.velocity[2] = 0.;
        let path = body.prepare_motion([0.; 3], [0.; 3], dt, config).unwrap();
        assert!(separating_prefix(&path, shape, &fixed, DVec3::Z, 0.).is_err());
    }

    #[test]
    fn zero_spin_with_inertia_skims_a_gap_but_still_finds_return_under_load() {
        let config = Config {
            max_angular_error_rad: 1e-5,
            min_step_s: 1e-9,
            max_arcs: 10000,
            max_trials: 30000,
        };
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 0.25, DVec3::Y * 0.25, DVec3::Z * 0.25],
        };
        let mut body = physics::contact::ContactBody {
            motion: physics::gravity::Body {
                mass: 1.,
                position: [0.; 3],
                velocity: [0.; 3],
            },
            spin: None,
        };
        let wall = body.prepare_motion([0.; 3], [0.; 3], 0.01, config).unwrap();
        body.motion.position = [-0.500001, 0., 0.5 + 6e-14];
        body.motion.velocity = [0.2, 0., 0.];
        body.spin = Some(physics::rotation::Spin {
            orientation: DQuat::IDENTITY.to_array(),
            angular_momentum: [0.; 3],
            inertia: [1.; 3],
        });
        let fly = |body: physics::contact::ContactBody, force| {
            let path = body.prepare_motion(force, [0.; 3], 0.01, config).unwrap();
            sweep_nominal_rigid_contact(&path, shape, &wall, shape, &mut 128, &mut 512).unwrap()
        };
        assert!(fly(body, [0.; 3]).is_none());
        body.motion.position[2] = 0.500005;
        let hit = fly(body, [0., 0., -0.4]).expect("the downward parabola crosses the wall");
        assert!((hit.time_s - 0.005).abs() < 1e-8);
    }

    #[test]
    fn nominal_fixed_axis_gap_covers_small_motion_but_not_a_closing_interval() {
        let config = Config {
            max_angular_error_rad: 1e-5,
            min_step_s: 1e-9,
            max_arcs: 10000,
            max_trials: 30000,
        };
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 0.04, DVec3::Y * 0.02, DVec3::Z * 0.02],
        };
        let body = |x, velocity, spin| physics::contact::ContactBody {
            motion: physics::gravity::Body {
                mass: 1.,
                position: [x, 0., 0.],
                velocity: [velocity, 0., 0.],
            },
            spin: Some(physics::rotation::Spin {
                orientation: [0., 0., 0., 1.],
                angular_momentum: [0., spin, 0.],
                inertia: [1.; 3],
            }),
        };
        let wall = body(0., 0., 0.)
            .prepare_motion([0.; 3], [0.; 3], 0.02, config)
            .unwrap();
        let start = body(-0.080000000000006, 0., 1e-13);
        let small = start
            .prepare_motion([0.; 3], [0.; 3], 0.02, config)
            .unwrap();
        assert!(
            sweep_nominal_rigid_contact(&small, shape, &wall, shape, &mut 10000, &mut 10000)
                .unwrap()
                .is_none()
        );
        assert_eq!(small.initial(), start);
        assert_ne!(
            small.end().spin.unwrap().orientation,
            start.spin.unwrap().orientation
        );
        let mut approaching = start;
        approaching.motion.velocity[0] = 1e-10;
        let closing = approaching
            .prepare_motion([0.; 3], [0.; 3], 0.02, config)
            .unwrap();
        let hit = sweep_nominal_rigid_contact(&closing, shape, &wall, shape, &mut 128, &mut 128)
            .unwrap()
            .unwrap();
        assert_eq!(hit.normal, -DVec3::X);
        assert!(hit.time_s < 1e-4);
        // The represented nominal arc is the contract here, not the true
        // torque-driven orbit or an interval transcendental evaluation proof.
    }

    #[test]
    fn separating_touch_is_not_an_impact_and_does_not_hide_accelerated_return() {
        let config = Config {
            max_angular_error_rad: 1e-5,
            min_step_s: 1e-9,
            max_arcs: 10000,
            max_trials: 30000,
        };
        let body = |x, v| physics::contact::ContactBody {
            motion: physics::gravity::Body {
                mass: 1.,
                position: [x, 0., 0.],
                velocity: [v, 0., 0.],
            },
            spin: None,
        };
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 0.5, DVec3::Y * 0.5, DVec3::Z * 0.5],
        };
        let wall = body(0., 0.)
            .prepare_motion([0.; 3], [0.; 3], 1.1, config)
            .unwrap();
        let outward = body(-1., -1.)
            .prepare_motion([0.; 3], [0.; 3], 1.1, config)
            .unwrap();
        assert!(
            sweep_nominal_rigid_contact(&outward, shape, &wall, shape, &mut 10000, &mut 10000)
                .unwrap()
                .is_none()
        );
        let returning = body(-1., -1.)
            .prepare_motion([2., 0., 0.], [0.; 3], 1.1, config)
            .unwrap();
        let hit =
            sweep_nominal_rigid_contact(&returning, shape, &wall, shape, &mut 10000, &mut 10000)
                .unwrap()
                .unwrap();
        assert!((hit.time_s - 1.).abs() < 1e-12);
        let resting = body(-1., 0.)
            .prepare_motion([0.; 3], [0.; 3], 1.1, config)
            .unwrap();
        assert!(
            sweep_nominal_rigid_contact(&resting, shape, &wall, shape, &mut 10000, &mut 10000)
                .unwrap()
                .is_none()
        );
        let sliding = body((-1.0_f64).next_down(), 0.)
            .prepare_motion([0., -9.81, 0.], [0.; 3], 1.1, config)
            .unwrap();
        assert!(
            sweep_nominal_rigid_contact(&sliding, shape, &wall, shape, &mut 8, &mut 8)
                .unwrap()
                .is_none()
        );
        let closing = body(-1.000001, 0.001)
            .prepare_motion([0., -9.81, 0.], [0.; 3], 1.1, config)
            .unwrap();
        let hit = sweep_nominal_rigid_contact(&closing, shape, &wall, shape, &mut 128, &mut 128)
            .unwrap()
            .unwrap();
        assert_eq!(hit.normal, -DVec3::X);
        assert!((hit.time_s - 0.001).abs() < 1e-9);
        let moving_wall = body(0., 0.002)
            .prepare_motion([0.; 3], [0.; 3], 1.1, config)
            .unwrap();
        let closing = body(-1.000001, 0.003)
            .prepare_motion([0., -9.81, 0.], [0.; 3], 1.1, config)
            .unwrap();
        let hit =
            sweep_nominal_rigid_contact(&closing, shape, &moving_wall, shape, &mut 128, &mut 128)
                .unwrap()
                .unwrap();
        assert_eq!(hit.normal, -DVec3::X);
        assert!((hit.time_s - 0.001).abs() < 1e-9);
        assert!((hit.point.x - (-0.5 + 0.002 * hit.time_s)).abs() < hit.tolerance_m);
    }
    #[test]
    fn unresolved_rotating_face_touch_is_rejected_instead_of_declared_clear() {
        let config = Config {
            max_angular_error_rad: 1e-5,
            min_step_s: 1e-9,
            max_arcs: 10000,
            max_trials: 30000,
        };
        let body = |x, spin| physics::contact::ContactBody {
            motion: physics::gravity::Body {
                mass: 1.,
                position: [x, 0., 0.],
                velocity: [0.; 3],
            },
            spin,
        };
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 0.5, DVec3::Y * 0.5, DVec3::Z * 0.5],
        };
        let a = body(
            -1.,
            Some(Spin {
                orientation: [0., 0., 0., 1.],
                angular_momentum: [0., 0., 2.],
                inertia: [1.; 3],
            }),
        )
        .prepare_motion([0.; 3], [0.; 3], 0.1, config)
        .unwrap();
        let b = body(0., None)
            .prepare_motion([0.; 3], [0.; 3], 0.1, config)
            .unwrap();
        assert_eq!(
            sweep_nominal_rigid_contact(&a, shape, &b, shape, &mut 10000, &mut 10000).unwrap_err(),
            PhysicsError::SweepBudget
        );
    }
    #[test]
    fn trajectory_point_witness_drives_off_center_reciprocal_impulse() {
        let config = Config {
            max_angular_error_rad: 1e-5,
            min_step_s: 1e-9,
            max_arcs: 10000,
            max_trials: 30000,
        };
        let body = |mass, position, velocity| physics::contact::ContactBody {
            motion: physics::gravity::Body {
                mass,
                position,
                velocity,
            },
            spin: Some(Spin {
                orientation: [0., 0., 0., 1.],
                angular_momentum: [0.; 3],
                inertia: [1.; 3],
            }),
        };
        let a = body(1., [-2., 0.5, 0.], [2., 0., 0.])
            .prepare_motion([0.5, 0., 0.], [0.; 3], 1., config)
            .unwrap();
        let b = body(2., [0.; 3], [0.; 3])
            .prepare_motion([0.; 3], [0.; 3], 1., config)
            .unwrap();
        let shape = |half: f64| AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * half, DVec3::Y * half, DVec3::Z * half],
        };
        let sa = shape(0.2);
        let sb = shape(0.5);
        let hit = sweep_nominal_rigid_contact(&a, sa, &b, sb, &mut 10000, &mut 10000)
            .unwrap()
            .unwrap();
        let exact = -4. + 2. * 5.3_f64.sqrt();
        assert!((hit.time_s - exact).abs() < 1e-12);
        assert!((hit.point - DVec3::new(-0.5, 0.4, 0.)).length() < 1e-12);
        for (state, shape) in [(hit.first, sa), (hit.second, sb)] {
            let q = DQuat::from_array(state.spin.unwrap().orientation);
            let local = q.conjugate() * (hit.point - DVec3::from_array(state.motion.position));
            for k in 0..3 {
                assert!(local[k].abs() <= shape.edges[k].length() + hit.tolerance_m);
            }
        }
        assert!(hit.model_error_m > 0.);
        let first = hit.first;
        let second = hit.second;
        let energy = first.energy().unwrap() + second.energy().unwrap();
        let angular = |s: physics::contact::ContactBody| {
            DVec3::from_array(s.motion.position)
                .cross(DVec3::from_array(s.motion.velocity) * s.motion.mass)
                + DVec3::from_array(s.spin.unwrap().angular_momentum)
        };
        let momentum =
            |s: physics::contact::ContactBody| DVec3::from_array(s.motion.velocity) * s.motion.mass;
        let before_l = angular(first) + angular(second);
        let before_p = momentum(first) + momentum(second);
        let event = physics::rigid_motion::prepare_impact(
            &a,
            &b,
            hit.time_s,
            hit.point.to_array(),
            hit.normal.to_array(),
            0.6,
            config,
        )
        .unwrap();
        let first = event.first;
        let second = event.second;
        let report = event.impulse;
        assert_eq!(event.first_remainder.as_ref().unwrap().initial(), first);
        assert_eq!(event.second_remainder.as_ref().unwrap().initial(), second);
        assert!(event.endpoints().iter().all(|body| body.energy().is_ok()));
        assert!(
            (first.energy().unwrap() + second.energy().unwrap() + report.dissipated_energy
                - energy)
                .abs()
                < 1e-12
        );
        assert!((angular(first) + angular(second) - before_l).length() < 1e-12);
        assert!((momentum(first) + momentum(second) - before_p).length() < 1e-12);
        assert!(second.spin.unwrap().angular_momentum[2] < 0.);
        assert_eq!(a.sample(hit.time_s).unwrap(), hit.first);
        assert_eq!(b.sample(hit.time_s).unwrap(), hit.second);
        assert_eq!(
            sweep_nominal_rigid_contact(&a, sa, &b, sb, &mut 0, &mut 0).unwrap_err(),
            PhysicsError::SweepBudget
        );
        let overlapping = body(1., [0.; 3], [0.; 3])
            .prepare_motion([0.; 3], [0.; 3], 1., config)
            .unwrap();
        assert_eq!(
            sweep_nominal_rigid_contact(&overlapping, sa, &b, sb, &mut 10000, &mut 10000)
                .unwrap_err(),
            PhysicsError::InitialOverlap
        );
    }
    #[test]
    fn reciprocal_accelerating_bodies_find_analytic_contact_and_reverse_normal() {
        let config = Config {
            max_angular_error_rad: 1e-4,
            min_step_s: 1e-9,
            max_arcs: 10000,
            max_trials: 30000,
        };
        let prepare = |sign: f64| {
            physics::contact::ContactBody {
                motion: physics::gravity::Body {
                    mass: 1.,
                    position: [-2. * sign, 0., 0.],
                    velocity: [2. * sign, 0., 0.],
                },
                spin: None,
            }
            .prepare_motion([2. * sign, 0., 0.], [0.; 3], 1., config)
            .unwrap()
        };
        let a = prepare(1.);
        let b = prepare(-1.);
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 0.1, DVec3::Y * 0.1, DVec3::Z * 0.1],
        };
        let hit = sweep_rigid_motions(&a, shape, &b, shape, &mut 10000, &mut 10000).unwrap();
        let reverse = sweep_rigid_motions(&b, shape, &a, shape, &mut 10000, &mut 10000).unwrap();
        let exact = 2.9_f64.sqrt() - 1.;
        assert!((hit.time_s - exact).abs() < 1e-6);
        assert!((hit.time_s - reverse.time_s).abs() < 1e-12);
        assert!((hit.normal.unwrap() + reverse.normal.unwrap()).length() < 1e-12);
        assert_eq!(
            sweep_rigid_motions(&a, shape, &b, shape, &mut 0, &mut 0).unwrap_err(),
            PhysicsError::SweepBudget
        );
    }
    #[test]
    fn two_torque_paths_merge_distinct_knots_and_keep_world_normal_reciprocal() {
        let config = Config {
            max_angular_error_rad: 1e-5,
            min_step_s: 1e-9,
            max_arcs: 20000,
            max_trials: 60000,
        };
        let prepare = |position, momentum, force, torque| {
            physics::contact::ContactBody {
                motion: physics::gravity::Body {
                    mass: 1.,
                    position,
                    velocity: [0.; 3],
                },
                spin: Some(Spin {
                    orientation: [0., 0., 0., 1.],
                    angular_momentum: momentum,
                    inertia: [1.; 3],
                }),
            }
            .prepare_motion(force, torque, 1., config)
            .unwrap()
        };
        let a = prepare(
            [0.; 3],
            [0., 0., std::f64::consts::PI],
            [0.1, 0., 0.],
            [0., 0., 0.02],
        );
        let b = prepare(
            [0., 1.8, 0.],
            [0., 0., -0.7],
            [-0.1, 0., 0.],
            [0., 0., -0.005],
        );
        assert_ne!(
            a.rotation().unwrap().segments().len(),
            b.rotation().unwrap().segments().len()
        );
        let rod = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 2., DVec3::Y * 0.02, DVec3::Z * 0.02],
        };
        let box_shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 0.05, DVec3::Y * 0.05, DVec3::Z * 0.05],
        };
        let hit = sweep_rigid_motions(&a, rod, &b, box_shape, &mut 100000, &mut 100000).unwrap();
        let reverse =
            sweep_rigid_motions(&b, box_shape, &a, rod, &mut 100000, &mut 100000).unwrap();
        assert!(hit.time_s > 0.3 && hit.time_s < 0.5);
        assert!((hit.time_s - reverse.time_s).abs() < 1e-5);
        assert!((hit.normal.unwrap() + reverse.normal.unwrap()).length() < 1e-4);
        assert!(hit.model_error_m > 0. && reverse.model_error_m > 0.);
        let contact = sweep_nominal_rigid_contact(&a, rod, &b, box_shape, &mut 100000, &mut 100000)
            .unwrap()
            .unwrap();
        assert!(contact.time_s >= hit.time_s);
        for (body, shape) in [(contact.first, rod), (contact.second, box_shape)] {
            let q = DQuat::from_array(body.spin.unwrap().orientation);
            let local = q.conjugate() * (contact.point - DVec3::from_array(body.motion.position))
                - shape.center;
            let inverse =
                glam::DMat3::from_cols(shape.edges[0], shape.edges[1], shape.edges[2]).inverse();
            let coordinates = inverse * local;
            for k in 0..3 {
                assert!(
                    coordinates[k].abs()
                        <= 1. + contact.tolerance_m * inverse.transpose().col(k).length() * 4.
                );
            }
        }
    }
    #[test]
    fn accelerating_com_reversal_finds_contact_with_identical_clear_endpoints() {
        let body = physics::contact::ContactBody {
            motion: physics::gravity::Body {
                mass: 1.,
                position: [-2., 0., 0.],
                velocity: [4., 0., 0.],
            },
            spin: None,
        };
        let config = Config {
            max_angular_error_rad: 1e-4,
            min_step_s: 1e-9,
            max_arcs: 10000,
            max_trials: 30000,
        };
        let path = body
            .prepare_motion([-4., 0., 0.], [0.; 3], 2., config)
            .unwrap();
        assert_eq!(path.initial().motion.position, path.end().motion.position);
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 0.1, DVec3::Y * 0.1, DVec3::Z * 0.1],
        };
        let wall = shape;
        let hit = sweep_rigid_motion_static(&path, shape, &[wall], &mut 10000, &mut 10000).unwrap();
        let exact = 1. - 0.1_f64.sqrt();
        assert!(hit.normal.is_some());
        assert!(
            (hit.time_s - exact).abs() < 1e-6,
            "{} vs {}",
            hit.time_s,
            exact
        );
        assert!(hit.time_s <= exact + 1e-12);
        let far = AffineBox {
            center: DVec3::new(0., 2., 0.),
            ..wall
        };
        assert!(
            sweep_rigid_motion_static(&path, shape, &[far], &mut 10000, &mut 10000)
                .unwrap()
                .normal
                .is_none()
        );
        assert_eq!(
            sweep_rigid_motion_static(&path, shape, &[wall], &mut 0, &mut 0).unwrap_err(),
            PhysicsError::SweepBudget
        );
    }
    #[test]
    fn accelerated_rotating_shape_matches_independent_spherical_pose_scan() {
        let body = physics::contact::ContactBody {
            motion: physics::gravity::Body {
                mass: 1.,
                position: [-1., 0., 0.],
                velocity: [0.; 3],
            },
            spin: Some(Spin {
                orientation: [0., 0., 0., 1.],
                angular_momentum: [0., 0., 4.],
                inertia: [1.; 3],
            }),
        };
        let path = body
            .prepare_motion(
                [2., 0., 0.],
                [0.; 3],
                0.5,
                Config {
                    max_angular_error_rad: 1e-4,
                    min_step_s: 1e-9,
                    max_arcs: 10000,
                    max_trials: 30000,
                },
            )
            .unwrap();
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X, DVec3::Y * 0.02, DVec3::Z * 0.02],
        };
        let wall = AffineBox {
            center: DVec3::new(-0.85, 0.8, 0.),
            edges: [DVec3::X * 0.03, DVec3::Y * 0.03, DVec3::Z * 0.03],
        };
        let analytic = |t: f64| {
            let q = DQuat::from_rotation_z(4. * t);
            (
                DVec3::new(-1. + t * t, 0., 0.),
                shape.edges.map(|edge| q * edge),
            )
        };
        for t in [0., 0.5] {
            let (center, edges) = analytic(t);
            assert!(wall.penetration_affine(center, edges).is_none());
        }
        let reference = (1..=20000)
            .map(|i| i as f64 * 0.5 / 20000.)
            .find(|&t| {
                let (center, edges) = analytic(t);
                wall.penetration_affine(center, edges).is_some()
            })
            .expect("analytic transient contact");
        let hit = sweep_rigid_motion_static(&path, shape, &[wall], &mut 10000, &mut 10000).unwrap();
        assert!(hit.normal.is_some());
        assert!(hit.time_s <= reference);
        assert!(
            (hit.time_s - reference).abs() < 1e-4,
            "{} vs {}",
            hit.time_s,
            reference
        );
    }
    #[test]
    fn admitted_precessing_path_is_swept_with_model_envelope_not_fake_impact() {
        let spin = Spin {
            orientation: [0., 0., 0., 1.],
            angular_momentum: [0.1, 0.2, 1.5],
            inertia: [1., 1.1, 1.2],
        };
        let path = spin
            .prepare_path(
                [0.; 3],
                2.6,
                Config {
                    max_angular_error_rad: 0.002,
                    min_step_s: 1e-9,
                    max_arcs: 30_000,
                    max_trials: 100_000,
                },
            )
            .unwrap();
        let shape = AffineBox {
            center: DVec3::ZERO,
            edges: [DVec3::X * 2., DVec3::Y * 0.02, DVec3::Z * 0.02],
        };
        let wall = AffineBox {
            center: DVec3::new(0., 1.8, 0.),
            edges: [DVec3::X * 0.05, DVec3::Y * 0.05, DVec3::Z * 0.5],
        };
        let hit = sweep_spin_path_static(
            &path,
            DVec3::ZERO,
            DVec3::ZERO,
            shape,
            &[wall],
            &mut 100_000,
            &mut 100_000,
        )
        .unwrap();
        assert!(hit.normal.is_some());
        assert!(hit.time_s > 0. && hit.time_s < path.duration());
        assert!(hit.model_error_m > 0. && hit.model_error_m <= 0.005);
        let far = AffineBox {
            center: DVec3::new(20., 20., 20.),
            ..wall
        };
        let clear = sweep_spin_path_static(
            &path,
            DVec3::ZERO,
            DVec3::ZERO,
            shape,
            &[far],
            &mut 100_000,
            &mut 100_000,
        )
        .unwrap();
        assert!(clear.normal.is_none());
        assert_eq!(clear.time_s, path.duration());
        assert_eq!(
            sweep_spin_path_static(
                &path,
                DVec3::ZERO,
                DVec3::ZERO,
                shape,
                &[wall],
                &mut 0,
                &mut 0
            )
            .unwrap_err(),
            PhysicsError::SweepBudget
        );
        println!(
            "SPIN_MODEL_SWEEP arcs={} time_s={} error_m={}",
            path.segments().len(),
            hit.time_s,
            hit.model_error_m
        );
    }
}
