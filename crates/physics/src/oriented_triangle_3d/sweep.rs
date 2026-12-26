//! Conservative continuous collision detection for oriented bodies against a
//! static triangle mesh.
//!
//! A part of a body with centre-of-mass velocity `v_com`, angular velocity
//! `omega` and arm `arm = part_center - com` has part-centre position
//! `com + v_com * t + R(t) * arm`. Against a fixed triangle, on any fixed unit
//! axis `n`, the projected gap therefore obeys
//!
//! ```text
//! gap_n(t) >= gap_n(0)
//!           - (|v_com . n| + |omega| * (|arm| + rotation_radius)) * t
//! ```
//!
//! because the COM translates at `v_com`, the part centre orbits its COM at
//! speed at most `|omega| * |arm|`, and the part's support radius on a fixed
//! axis can grow no faster than `|omega| * rotation_radius` (the sum of half
//! extents for a box, the half segment for a capsule, zero for a sphere and
//! for the sphere part of a capsule). Using the instantaneous part-centre
//! velocity `v_com + omega x arm` instead of the orbit bound is not
//! conservative: a rotor whose orbit is momentarily perpendicular to `n` has
//! zero initial closing velocity along `n`, yet its orbit can carry the part
//! into the triangle within the horizon (this is exactly how a spinning
//! composite previously tunnelled through a thin wall). Contact requires
//! `gap_n <= tolerance` on every axis, so any axis with positive initial
//! clearance separates the part from the triangle until the clearance closes;
//! the maximum of `clearance / closing_rate` over the candidate axes is a
//! conservative lower bound on the first contact time. Pure COM translation
//! along the current separating normal reduces to the exact entry time; rotating
//! shapes and orbiting composite parts use the conservative closing rate.
//!
//! The swept broad-phase reach and the near-contact band substep limit use the
//! same decomposition: `(|v_com| + |omega| * (|arm| + bounding_radius))` for the
//! reach and `(|v_com| + |omega| * (|arm| + rotation_radius))` for the closing
//! speed. Pairs inside the near-contact band are advanced in
//! feature-size-limited substeps instead of being swept, so grazing spin or
//! orbit cannot loop asymptotically or tunnel.
use super::contacts::{
    shape_bounding_radius, shape_rotation_radius, shape_triangle_gap, shape_triangle_proximity,
    tri_geom, triangle_contact_band, triangle_contact_tolerance,
};
use super::mesh::TriangleMesh3D;
use super::solver::{World, validate_and_step};
use super::{MAX_BROADPHASE_CANDIDATES_3D, MAX_IMPACTS_3D, MeshBodies3D, OrientedTriangle3dError};
use crate::math::{cross, dot, finite3, norm, scale};
use crate::oriented_composite_3d::CompositeWorldShape;
use crate::triangle_3d::StaticTriangle3D;

fn normalize3(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = norm(vector);
    (length.is_finite() && length > 0.0).then(|| scale(vector, length.recip()))
}

/// Conservative lower bound on the first time a part can come within
/// `tolerance` of a static triangle, or `None` when some candidate axis proves
/// the pair stays separated for the whole `horizon`.
///
/// `com_velocity` is the owning body's centre-of-mass velocity and `orbit_radius`
/// is `|part_center - com|`. The part centre moves as
/// `com + velocity * t + R(t) * arm`, so on a fixed axis `n` its projection
/// changes at rate at most `|com_velocity . n| + |omega| * |arm|`, while the
/// part's support radius on `n` grows at rate at most
/// `|omega| * rotation_radius`. The closing rate used below is the sum.
#[allow(clippy::too_many_arguments)]
pub(crate) fn swept_lower_bound(
    shape: CompositeWorldShape,
    center: [f64; 3],
    com_velocity: [f64; 3],
    angular_velocity: [f64; 3],
    orbit_radius: f64,
    triangle: &StaticTriangle3D,
    gap_normal: [f64; 3],
    tolerance: f64,
    horizon: f64,
) -> Option<f64> {
    let geom = tri_geom(triangle)?;
    let mut axes: Vec<[f64; 3]> = Vec::with_capacity(24);
    let mut push = |vector: [f64; 3]| {
        if let Some(unit) = normalize3(vector) {
            axes.push(unit);
        }
    };
    push(gap_normal);
    push(geom.normal);
    let mut shape_axes: Vec<[f64; 3]> = Vec::new();
    match shape {
        CompositeWorldShape::Box(obb) => {
            for axis in obb.axes() {
                push(axis);
                shape_axes.push(axis);
            }
        }
        CompositeWorldShape::Capsule(capsule) => {
            push(capsule.axis);
            shape_axes.push(capsule.axis);
        }
        CompositeWorldShape::Sphere { .. } => {}
    }
    for axis in &shape_axes {
        for edge in &geom.edges {
            push(cross(*axis, *edge));
        }
    }
    for edge in &geom.edges {
        push(*edge);
    }
    if axes.is_empty() {
        return None;
    }
    let rotation = norm(angular_velocity) * (orbit_radius + shape_rotation_radius(shape));
    let rotation_speed = if rotation.is_finite() && orbit_radius.is_finite() {
        rotation
    } else {
        return None;
    };
    let mut lower = 0.0_f64;
    for axis in axes {
        let first = dot(geom.a, axis);
        let second = dot(geom.b, axis);
        let third = dot(geom.c, axis);
        let minimum = first.min(second).min(third);
        let maximum = first.max(second).max(third);
        let triangle_center = 0.5 * (minimum + maximum);
        let triangle_half = 0.5 * (maximum - minimum);
        let offset = triangle_center - dot(center, axis);
        let projected_gap = offset.abs() - shape.support(axis) - triangle_half;
        let clearance = projected_gap - tolerance;
        if clearance <= 0.0 || !clearance.is_finite() {
            continue;
        }
        let closing = dot(com_velocity, axis).abs() + rotation_speed;
        if closing <= 0.0 || !closing.is_finite() {
            // This fixed axis keeps its gap above the tolerance for the whole
            // horizon: the pair cannot touch.
            return None;
        }
        let time = clearance / closing;
        if !time.is_finite() || time >= horizon {
            return None;
        }
        if time > lower {
            lower = time;
        }
    }
    Some(lower)
}

impl World {
    /// Minimum advance allowed by pairs inside the near-contact band: the
    /// part's smallest feature divided by the closing speed, so a contact
    /// cannot be skipped and a thin triangle cannot pass through the shape in
    /// one substep.
    fn contact_advance_limit(
        &self,
        mesh: &TriangleMesh3D,
        remaining: f64,
    ) -> Result<f64, OrientedTriangle3dError> {
        let mut limit = remaining;
        let mut examined = 0usize;
        let mut candidates: Vec<u32> = Vec::new();
        for part_index in 0..self.parts.len() {
            let shape = self.part_shape_at(part_index);
            let margin = self.broadphase_margin(part_index, mesh);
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
            mesh.query_aabb_raw(min, max, &mut candidates);
            examined += candidates.len();
            if examined > MAX_BROADPHASE_CANDIDATES_3D {
                return Err(OrientedTriangle3dError::Capacity);
            }
            if candidates.is_empty() {
                continue;
            }
            let (_, com_velocity, angular_velocity, arm) = self.part_kinematics(part_index);
            let closing = norm(com_velocity)
                + norm(angular_velocity) * (norm(arm) + shape_rotation_radius(shape));
            if closing <= 0.0 || !closing.is_finite() {
                continue;
            }
            let allowance = shape.min_feature();
            if allowance <= 0.0 || !allowance.is_finite() {
                continue;
            }
            for &triangle_index in &candidates {
                let triangle = mesh.triangle(triangle_index as usize);
                let band = triangle_contact_band(shape, &triangle);
                if shape_triangle_gap(shape, &triangle) <= band {
                    limit = limit.min(allowance / closing);
                    break;
                }
            }
        }
        Ok(limit)
    }

    /// Conservative lower bound on the earliest impact over every part and
    /// candidate triangle within the remaining horizon.
    fn earliest_impact(
        &self,
        mesh: &TriangleMesh3D,
        remaining: f64,
    ) -> Result<Option<f64>, OrientedTriangle3dError> {
        let mut earliest: Option<f64> = None;
        let mut examined = 0usize;
        let mut candidates: Vec<u32> = Vec::new();
        for part_index in 0..self.parts.len() {
            let shape = self.part_shape_at(part_index);
            let (center, com_velocity, angular_velocity, arm) = self.part_kinematics(part_index);
            if !finite3(center)
                || !finite3(com_velocity)
                || !finite3(angular_velocity)
                || !finite3(arm)
            {
                continue;
            }
            let margin = self.broadphase_margin(part_index, mesh);
            let aabb = shape.aabb();
            // The part centre is `com + R(t) * arm`: over the horizon it can
            // translate with the COM and orbit the COM by at most
            // `|omega| * |arm| * t`; the shape itself rotates about the part
            // centre with radius at most `bounding_radius`.
            let spin = norm(angular_velocity) * (norm(arm) + shape_bounding_radius(shape));
            let reach = (norm(com_velocity) + spin) * remaining + margin;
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
                return Err(OrientedTriangle3dError::Capacity);
            }
            for &triangle_index in &candidates {
                let triangle = mesh.triangle(triangle_index as usize);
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

    pub(super) fn run_continuous(
        &mut self,
        mesh: &TriangleMesh3D,
        gravity: [f64; 3],
        dt: f64,
        iterations: usize,
    ) -> Result<(), OrientedTriangle3dError> {
        let mut remaining = dt;
        for _ in 0..MAX_IMPACTS_3D {
            self.project_positions(mesh, iterations)?;
            let mut contacts = self.collect_contacts(mesh)?;
            self.solve_contacts(&mut contacts, iterations);
            if remaining <= 0.0 {
                self.settle(&contacts, gravity, dt);
                return Ok(());
            }
            let contact_limit = self.contact_advance_limit(mesh, remaining)?;
            let impact = self.earliest_impact(mesh, remaining)?;
            let advance = match impact {
                Some(time) if time > 0.0 => time.min(contact_limit).min(remaining),
                Some(_) => (remaining * 1e-9).max(f64::MIN_POSITIVE).min(remaining),
                None => contact_limit.min(remaining),
            };
            if advance <= 0.0 || !advance.is_finite() {
                return Err(OrientedTriangle3dError::Capacity);
            }
            self.advance(advance)?;
            remaining = (remaining - advance).max(0.0);
        }
        Err(OrientedTriangle3dError::Capacity)
    }
}

/// Continuous variant of [`step_oriented_bodies_against_mesh_3d`] with
/// conservative CCD for fast or rotating bodies against thin triangle meshes.
///
/// Each tick advances to conservative lower bounds of the earliest impact and
/// resolves contacts there before integrating the remaining time. Pure
/// translation along the current separating normal reduces to the exact entry
/// time into the contact tolerance band (`gap / |v_com . n|`); rotating shapes
/// and orbiting composite parts use a conservative closing rate
/// (`|v_com . n| + |omega| * (|arm| + rotation_radius)`), so the sweep is
/// conservative rather than closed-form for spin and orbit. The swept reach
/// and band substep limits include the same `|omega| * |arm|` orbit term. Pairs
/// inside the near-contact band advance in feature-size-limited substeps so
/// fast or spinning bodies and fast-spinning composites cannot tunnel through
/// a thin mesh.
///
/// # Errors
/// Same validation and capacity errors as
/// [`step_oriented_bodies_against_mesh_3d`]; every error leaves the caller's
/// body slices unchanged.
pub fn step_oriented_bodies_against_mesh_3d_ccd(
    bodies: MeshBodies3D<'_>,
    mesh: &TriangleMesh3D,
    gravity: [f64; 3],
    dt: f64,
    iterations: usize,
) -> Result<(), OrientedTriangle3dError> {
    validate_and_step(bodies, mesh, gravity, dt, iterations, true)
}
