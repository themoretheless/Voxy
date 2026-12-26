//! Oriented capsule and box geometry: primitives, solid-capsule inertia,
//! closest points, contact manifolds, ray casts and conservative sweep helpers.
//!
//! # Solid capsule inertia
//!
//! A capsule of mass `m`, radius `r` and half segment length `L` is a cylinder
//! of height `2L` plus two hemispheres of radius `r`, all with the same density.
//! Their volumes are `V_cyl = 2*pi*r^2*L` and `V_hemi = (2/3)*pi*r^3` per cap,
//! so the mass fractions are `m_cyl = m * 3L / (3L + 2r)` and
//! `m_hemi = m * r / (3L + 2r)` per hemisphere (two caps sum to `2r`).
//!
//! * About the symmetry axis:
//!   `I_axial = m_cyl * r^2 / 2 + 2 * m_hemi * (2/5) * r^2`.
//! * About any perpendicular axis through the centre:
//!   `I_perp = m_cyl * (L^2/3 + r^2/4) + 2 * m_hemi * (L^2 + (3/4)*L*r + (2/5)*r^2)`.
//!
//! The hemisphere term uses the parallel-axis theorem: a solid hemisphere's
//! centre of mass sits `3r/8` from its flat face and its diameter inertia about
//! the flat-face centre is `(2/5) * m_hemi * r^2`. Both limits are exact:
//! `L = 0` gives the solid sphere `2/5 m r^2` and `r -> 0` gives the thin rod
//! `m L^2 / 3`. The world inertia tensor is
//! `I = I_perp * (Id - a a^T) + I_axial * a a^T` for unit symmetry axis `a`,
//! with inverse `I^-1 = (1/I_perp) * (Id - a a^T) + (1/I_axial) * a a^T`; it is
//! evaluated through `CapsuleInertia3::apply` / `apply_inverse` without forming
//! a matrix in the solver.
//!
use super::{
    AXIS_UNIT_TOLERANCE, ORIENTATION_UNIT_TOLERANCE, add3, canonical_perpendicular, dot3, finite3,
    is_unit_quaternion, neg3, norm3, normalize_quaternion, normalize3, quaternion_length,
    quaternion_rotate, scale3, sub3,
};

/// Error type shared by the oriented-capsule geometry, bodies and solver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientedCapsule3dError {
    /// Malformed body, static shape or non-finite motion.
    InvalidBody,
    /// Bad timestep, gravity or iteration count.
    InvalidConfig,
    /// Body, static, contact or impact budget exceeded.
    Capacity,
}

impl std::fmt::Display for OrientedCapsule3dError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "oriented 3D capsule error: {self:?}")
    }
}

impl std::error::Error for OrientedCapsule3dError {}

fn valid_materials(restitution: f64, friction: f64) -> bool {
    restitution.is_finite()
        && (0.0..=1.0).contains(&restitution)
        && friction.is_finite()
        && friction >= 0.0
}

fn valid_unit_axis(axis: [f64; 3]) -> bool {
    finite3(axis) && (norm3(axis) - 1.0).abs() <= AXIS_UNIT_TOLERANCE
}

/// Axisymmetric solid-capsule inertia: axial and perpendicular components.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapsuleInertia3 {
    /// Inertia about the symmetry axis.
    pub axial: f64,
    /// Inertia about any perpendicular axis through the centre.
    pub perpendicular: f64,
}

impl CapsuleInertia3 {
    /// World inertia tensor `I = I_perp*(Id - a a^T) + I_axial*a a^T`.
    #[must_use]
    pub fn tensor(&self, axis: [f64; 3]) -> [[f64; 3]; 3] {
        let mut tensor = [[0.0; 3]; 3];
        for row in 0..3 {
            for column in 0..3 {
                let identity = if row == column { 1.0 } else { 0.0 };
                tensor[row][column] = self.perpendicular * (identity - axis[row] * axis[column])
                    + self.axial * axis[row] * axis[column];
            }
        }
        tensor
    }

    /// Applies the world inverse tensor to `vector`: `I^-1 * vector`.
    #[must_use]
    pub fn apply_inverse(&self, axis: [f64; 3], vector: [f64; 3]) -> [f64; 3] {
        let inverse_axial = self.axial.recip();
        let inverse_perpendicular = self.perpendicular.recip();
        let parallel = dot3(axis, vector);
        add3(
            scale3(vector, inverse_perpendicular),
            scale3(axis, (inverse_axial - inverse_perpendicular) * parallel),
        )
    }
}

/// Solid-capsule inertia about the centre (see module docs for the formulas).
#[must_use]
pub fn capsule_inertia_3d(mass: f64, half_segment: f64, radius: f64) -> CapsuleInertia3 {
    let denominator = 3.0 * half_segment + 2.0 * radius;
    let mass_cylinder = mass * 3.0 * half_segment / denominator;
    let mass_hemisphere = mass * radius / denominator;
    let radius_squared = radius * radius;
    let axial =
        0.5 * mass_cylinder * radius_squared + 2.0 * (2.0 / 5.0) * mass_hemisphere * radius_squared;
    let perpendicular = mass_cylinder * (half_segment * half_segment / 3.0 + radius_squared / 4.0)
        + 2.0
            * mass_hemisphere
            * (half_segment * half_segment
                + 0.75 * half_segment * radius
                + (2.0 / 5.0) * radius_squared);
    CapsuleInertia3 {
        axial,
        perpendicular,
    }
}

/// Inverse solid-capsule inertia components.
#[must_use]
pub fn capsule_inverse_inertia_3d(mass: f64, half_segment: f64, radius: f64) -> CapsuleInertia3 {
    let inertia = capsule_inertia_3d(mass, half_segment, radius);
    CapsuleInertia3 {
        axial: inertia.axial.recip(),
        perpendicular: inertia.perpendicular.recip(),
    }
}

/// World inertia tensor of a solid capsule whose symmetry axis is `axis`.
#[must_use]
pub fn capsule_inertia_tensor_3d(
    mass: f64,
    half_segment: f64,
    radius: f64,
    axis: [f64; 3],
) -> [[f64; 3]; 3] {
    capsule_inertia_3d(mass, half_segment, radius).tensor(axis)
}

/// World inverse inertia tensor of a solid capsule whose symmetry axis is `axis`.
#[must_use]
pub fn capsule_inverse_inertia_tensor_3d(
    mass: f64,
    half_segment: f64,
    radius: f64,
    axis: [f64; 3],
) -> [[f64; 3]; 3] {
    capsule_inverse_inertia_3d(mass, half_segment, radius).tensor(axis)
}

/// Applies the world inverse capsule inertia tensor to `vector`.
#[must_use]
pub fn capsule_inverse_inertia_apply(
    mass: f64,
    half_segment: f64,
    radius: f64,
    axis: [f64; 3],
    vector: [f64; 3],
) -> [f64; 3] {
    capsule_inertia_3d(mass, half_segment, radius).apply_inverse(axis, vector)
}

/// Oriented capsule: centre `center`, unit symmetry axis `axis`, half segment
/// length `half_segment` and radius `radius`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedCapsule3 {
    pub center: [f64; 3],
    pub axis: [f64; 3],
    pub half_segment: f64,
    pub radius: f64,
}

impl OrientedCapsule3 {
    /// Builds a capsule from a centre, symmetry axis (normalized), half segment
    /// length and radius.
    ///
    /// # Errors
    /// Rejects non-finite geometry, a zero/non-finite axis, negative half
    /// segment or non-positive radius.
    pub fn new(
        center: [f64; 3],
        axis: [f64; 3],
        half_segment: f64,
        radius: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        let axis = normalize3(axis).ok_or(OrientedCapsule3dError::InvalidBody)?;
        let capsule = Self {
            center,
            axis,
            half_segment,
            radius,
        };
        if capsule.valid() {
            Ok(capsule)
        } else {
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// Builds a capsule whose core segment runs from `start` to `end`.
    /// Coincident endpoints produce a sphere (`half_segment = 0`, axis `+Y`).
    ///
    /// # Errors
    /// Rejects non-finite endpoints or a non-positive radius.
    pub fn from_endpoints(
        start: [f64; 3],
        end: [f64; 3],
        radius: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        if !finite3(start) || !finite3(end) || !radius.is_finite() || radius <= 0.0 {
            return Err(OrientedCapsule3dError::InvalidBody);
        }
        let delta = sub3(end, start);
        let length = norm3(delta);
        let (center, axis, half_segment) = if length <= 1e-15 {
            (start, [0.0, 1.0, 0.0], 0.0)
        } else {
            let center = scale3(add3(start, end), 0.5);
            let axis = scale3(delta, length.recip());
            (center, axis, 0.5 * length)
        };
        let capsule = Self {
            center,
            axis,
            half_segment,
            radius,
        };
        if capsule.valid() {
            Ok(capsule)
        } else {
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// True when the geometry is finite, the axis is unit length within
    /// [`AXIS_UNIT_TOLERANCE`] and `radius > 0`, `half_segment >= 0`.
    #[must_use]
    pub fn valid(&self) -> bool {
        finite3(self.center)
            && valid_unit_axis(self.axis)
            && self.half_segment.is_finite()
            && self.half_segment >= 0.0
            && self.radius.is_finite()
            && self.radius > 0.0
    }

    /// Core segment endpoints in world space.
    #[must_use]
    pub fn endpoints(&self) -> ([f64; 3], [f64; 3]) {
        let offset = scale3(self.axis, self.half_segment);
        (sub3(self.center, offset), add3(self.center, offset))
    }

    /// Axis-aligned bounds as `(center, half_extents)`.
    #[must_use]
    pub fn aabb(&self) -> ([f64; 3], [f64; 3]) {
        let half_segment = self.half_segment;
        (
            self.center,
            [
                half_segment * self.axis[0].abs() + self.radius,
                half_segment * self.axis[1].abs() + self.radius,
                half_segment * self.axis[2].abs() + self.radius,
            ],
        )
    }
}

/// Oriented box: centre, half extents and body-to-world unit quaternion
/// `[x, y, z, w]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientedBox3D {
    pub center: [f64; 3],
    pub half_extents: [f64; 3],
    pub orientation: [f64; 4],
}

impl OrientedBox3D {
    /// Builds an oriented box, normalizing the supplied quaternion.
    ///
    /// # Errors
    /// Rejects non-finite geometry, non-positive half extents and a zero or
    /// non-finite quaternion.
    pub fn new(
        center: [f64; 3],
        half_extents: [f64; 3],
        orientation: [f64; 4],
    ) -> Result<Self, OrientedCapsule3dError> {
        let orientation =
            normalize_quaternion(orientation).ok_or(OrientedCapsule3dError::InvalidBody)?;
        let obb = Self {
            center,
            half_extents,
            orientation,
        };
        if obb.valid() {
            Ok(obb)
        } else {
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// Axis-aligned box with identity orientation.
    ///
    /// # Errors
    /// Rejects non-finite geometry or non-positive half extents.
    pub fn axis_aligned(
        center: [f64; 3],
        half_extents: [f64; 3],
    ) -> Result<Self, OrientedCapsule3dError> {
        Self::new(center, half_extents, [0.0, 0.0, 0.0, 1.0])
    }

    /// Builds an oriented box from three orthonormal world axes (local X, Y, Z).
    ///
    /// # Errors
    /// Rejects invalid geometry or axes that are not finite, unit and mutually
    /// orthogonal within `1e-6`.
    pub fn from_axes(
        center: [f64; 3],
        half_extents: [f64; 3],
        axes: [[f64; 3]; 3],
    ) -> Result<Self, OrientedCapsule3dError> {
        for (index, axis) in axes.iter().enumerate() {
            if !valid_unit_axis(*axis) {
                return Err(OrientedCapsule3dError::InvalidBody);
            }
            for other in axes.iter().skip(index + 1) {
                if dot3(*axis, *other).abs() > 1e-6 {
                    return Err(OrientedCapsule3dError::InvalidBody);
                }
            }
        }
        // Rotation matrix with `axes[j]` as column j, converted to a quaternion.
        let (ux, uy, uz) = (axes[0], axes[1], axes[2]);
        let m00 = ux[0];
        let m01 = uy[0];
        let m02 = uz[0];
        let m10 = ux[1];
        let m11 = uy[1];
        let m12 = uz[1];
        let m20 = ux[2];
        let m21 = uy[2];
        let m22 = uz[2];
        let trace = m00 + m11 + m22;
        let orientation = if trace > 0.0 {
            let s = 0.5 / (trace + 1.0).sqrt();
            [(m21 - m12) * s, (m02 - m20) * s, (m10 - m01) * s, 0.25 / s]
        } else if m00 > m11 && m00 > m22 {
            let s = 2.0 * (1.0 + m00 - m11 - m22).sqrt();
            [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
        } else if m11 > m22 {
            let s = 2.0 * (1.0 + m11 - m00 - m22).sqrt();
            [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
        } else {
            let s = 2.0 * (1.0 + m22 - m00 - m11).sqrt();
            [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
        };
        Self::new(center, half_extents, orientation)
    }

    /// True when the geometry is finite, half extents are positive and the
    /// orientation is a finite unit quaternion.
    #[must_use]
    pub fn valid(&self) -> bool {
        finite3(self.center)
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self.orientation.iter().all(|value| value.is_finite())
            && (quaternion_length(self.orientation) - 1.0).abs() <= ORIENTATION_UNIT_TOLERANCE
    }

    /// World directions of local X, Y and Z axes.
    #[must_use]
    pub fn axes(&self) -> [[f64; 3]; 3] {
        [
            quaternion_rotate(self.orientation, [1.0, 0.0, 0.0]),
            quaternion_rotate(self.orientation, [0.0, 1.0, 0.0]),
            quaternion_rotate(self.orientation, [0.0, 0.0, 1.0]),
        ]
    }

    /// World point for local box coordinates.
    #[must_use]
    pub fn local_to_world(&self, local: [f64; 3]) -> [f64; 3] {
        let axes = self.axes();
        add3(
            self.center,
            add3(
                scale3(axes[0], local[0]),
                add3(scale3(axes[1], local[1]), scale3(axes[2], local[2])),
            ),
        )
    }

    /// Local box coordinates for a world point.
    #[must_use]
    pub fn world_to_local(&self, point: [f64; 3]) -> [f64; 3] {
        let axes = self.axes();
        let relative = sub3(point, self.center);
        [
            dot3(relative, axes[0]),
            dot3(relative, axes[1]),
            dot3(relative, axes[2]),
        ]
    }

    /// Axis-aligned bounds as `(center, half_extents)` enclosing the box.
    #[must_use]
    pub fn aabb(&self) -> ([f64; 3], [f64; 3]) {
        let axes = self.axes();
        let mut half_extents = [0.0; 3];
        for (component, extent) in half_extents.iter_mut().enumerate() {
            *extent = self.half_extents[0] * axes[0][component].abs()
                + self.half_extents[1] * axes[1][component].abs()
                + self.half_extents[2] * axes[2][component].abs();
        }
        (self.center, half_extents)
    }
}

/// Static oriented capsule with material properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticOrientedCapsule3D {
    pub center: [f64; 3],
    pub axis: [f64; 3],
    pub half_segment: f64,
    pub radius: f64,
    pub restitution: f64,
    pub friction: f64,
}

impl StaticOrientedCapsule3D {
    /// Builds a static capsule, normalizing the axis.
    ///
    /// # Errors
    /// Rejects invalid geometry or out-of-range materials.
    pub fn new(
        center: [f64; 3],
        axis: [f64; 3],
        half_segment: f64,
        radius: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        let axis = normalize3(axis).ok_or(OrientedCapsule3dError::InvalidBody)?;
        let value = Self {
            center,
            axis,
            half_segment,
            radius,
            restitution,
            friction,
        };
        if value.valid() {
            Ok(value)
        } else {
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// Builds a static capsule from core segment endpoints.
    ///
    /// # Errors
    /// Rejects non-finite endpoints, non-positive radius or bad materials.
    pub fn from_endpoints(
        start: [f64; 3],
        end: [f64; 3],
        radius: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        let capsule = OrientedCapsule3::from_endpoints(start, end, radius)?;
        let value = Self {
            center: capsule.center,
            axis: capsule.axis,
            half_segment: capsule.half_segment,
            radius: capsule.radius,
            restitution,
            friction,
        };
        if value.valid() {
            Ok(value)
        } else {
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// True when geometry and materials are valid.
    #[must_use]
    pub fn valid(&self) -> bool {
        finite3(self.center)
            && valid_unit_axis(self.axis)
            && self.half_segment.is_finite()
            && self.half_segment >= 0.0
            && self.radius.is_finite()
            && self.radius > 0.0
            && valid_materials(self.restitution, self.friction)
    }

    /// Geometry view without material properties.
    #[must_use]
    pub fn shape(&self) -> OrientedCapsule3 {
        OrientedCapsule3 {
            center: self.center,
            axis: self.axis,
            half_segment: self.half_segment,
            radius: self.radius,
        }
    }
}

/// Static oriented box with material properties.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticOrientedBox3D {
    pub center: [f64; 3],
    pub half_extents: [f64; 3],
    pub orientation: [f64; 4],
    pub restitution: f64,
    pub friction: f64,
}

impl StaticOrientedBox3D {
    /// Builds a static oriented box, normalizing the quaternion.
    ///
    /// # Errors
    /// Rejects invalid geometry or out-of-range materials.
    pub fn new(
        center: [f64; 3],
        half_extents: [f64; 3],
        orientation: [f64; 4],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        let orientation =
            normalize_quaternion(orientation).ok_or(OrientedCapsule3dError::InvalidBody)?;
        let value = Self {
            center,
            half_extents,
            orientation,
            restitution,
            friction,
        };
        if value.valid() {
            Ok(value)
        } else {
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// Axis-aligned static box with identity orientation.
    ///
    /// # Errors
    /// Rejects invalid geometry or out-of-range materials.
    pub fn axis_aligned(
        center: [f64; 3],
        half_extents: [f64; 3],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        Self::new(
            center,
            half_extents,
            [0.0, 0.0, 0.0, 1.0],
            restitution,
            friction,
        )
    }

    /// Builds a static box from three orthonormal world axes.
    ///
    /// # Errors
    /// Rejects invalid geometry, axes or materials.
    pub fn from_axes(
        center: [f64; 3],
        half_extents: [f64; 3],
        axes: [[f64; 3]; 3],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedCapsule3dError> {
        let shape = OrientedBox3D::from_axes(center, half_extents, axes)?;
        let value = Self {
            center: shape.center,
            half_extents: shape.half_extents,
            orientation: shape.orientation,
            restitution,
            friction,
        };
        if value.valid() {
            Ok(value)
        } else {
            Err(OrientedCapsule3dError::InvalidBody)
        }
    }

    /// True when geometry and materials are valid.
    #[must_use]
    pub fn valid(&self) -> bool {
        finite3(self.center)
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && is_unit_quaternion(self.orientation)
            && valid_materials(self.restitution, self.friction)
    }

    /// Geometry view without material properties.
    #[must_use]
    pub fn shape(&self) -> OrientedBox3D {
        OrientedBox3D {
            center: self.center,
            half_extents: self.half_extents,
            orientation: self.orientation,
        }
    }
}

/// Unit quaternion `[x, y, z, w]` for a rotation of `angle` radians about
/// `axis`.
///
/// # Errors
/// Rejects a non-finite or zero axis and a non-finite angle.
pub fn quaternion_from_axis_angle(
    axis: [f64; 3],
    angle: f64,
) -> Result<[f64; 4], OrientedCapsule3dError> {
    let axis = normalize3(axis).ok_or(OrientedCapsule3dError::InvalidBody)?;
    if !angle.is_finite() {
        return Err(OrientedCapsule3dError::InvalidBody);
    }
    let (sin, cos) = libm::sincos(0.5 * angle);
    Ok([axis[0] * sin, axis[1] * sin, axis[2] * sin, cos])
}

/// Rotates a world vector by a finite non-zero quaternion.
///
/// # Errors
/// Rejects a zero/non-finite quaternion or non-finite vector.
pub fn rotate_by_orientation(
    orientation: [f64; 4],
    vector: [f64; 3],
) -> Result<[f64; 3], OrientedCapsule3dError> {
    let q = normalize_quaternion(orientation).ok_or(OrientedCapsule3dError::InvalidBody)?;
    if !finite3(vector) {
        return Err(OrientedCapsule3dError::InvalidBody);
    }
    Ok(quaternion_rotate(q, vector))
}

/// Closest point on a segment, clamped to the endpoints.
#[must_use]
pub fn closest_point_on_segment_3d(point: [f64; 3], start: [f64; 3], end: [f64; 3]) -> [f64; 3] {
    let direction = sub3(end, start);
    let length_squared = dot3(direction, direction);
    if !length_squared.is_finite() || length_squared <= 0.0 {
        return start;
    }
    let t = (dot3(sub3(point, start), direction) / length_squared).clamp(0.0, 1.0);
    add3(start, scale3(direction, t))
}

/// Closest pair of points between two segments `[a0, a1]` and `[b0, b1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentClosest3 {
    pub point_a: [f64; 3],
    pub point_b: [f64; 3],
    /// Segment parameter on the first segment, in `[0, 1]`.
    pub s: f64,
    /// Segment parameter on the second segment, in `[0, 1]`.
    pub t: f64,
    pub distance: f64,
}

/// Closest points between two segments.
///
/// Evaluates the four corners, the four boundary optima and (when the segments
/// are not parallel) the interior stationary point of the convex squared
/// distance, then picks the smallest distance. Exact ties are broken by the
/// lexicographically smallest `(s, t)`, so parallel overlapping segments report
/// a deterministic minimizing pair (the point on the first segment with the
/// smallest parameter). The reported points always lie on their segments.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn closest_points_segments_3d(
    a0: [f64; 3],
    a1: [f64; 3],
    b0: [f64; 3],
    b1: [f64; 3],
) -> SegmentClosest3 {
    let d1 = sub3(a1, a0);
    let d2 = sub3(b1, b0);
    let r = sub3(a0, b0);
    let a = dot3(d1, d1);
    let e = dot3(d2, d2);
    let b = dot3(d1, d2);
    let c = dot3(d1, r);
    let f = dot3(d2, r);
    let degenerate = 1e-24;

    let mut candidates: Vec<(f64, f64)> = Vec::with_capacity(10);
    candidates.push((0.0, 0.0));
    candidates.push((0.0, 1.0));
    candidates.push((1.0, 0.0));
    candidates.push((1.0, 1.0));
    if e > degenerate {
        candidates.push((0.0, (f / e).clamp(0.0, 1.0)));
        candidates.push((1.0, ((b + f) / e).clamp(0.0, 1.0)));
    }
    if a > degenerate {
        candidates.push(((-c / a).clamp(0.0, 1.0), 0.0));
        candidates.push((((b - c) / a).clamp(0.0, 1.0), 1.0));
    }
    if a > degenerate && e > degenerate {
        let denominator = a * e - b * b;
        if denominator > degenerate {
            let s = (b * f - c * e) / denominator;
            let t = (a * f - b * c) / denominator;
            if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
                candidates.push((s, t));
            }
        }
    }
    let evaluate = |s: f64, t: f64| -> ([f64; 3], [f64; 3], f64) {
        let point_a = add3(a0, scale3(d1, s));
        let point_b = add3(b0, scale3(d2, t));
        let delta = sub3(point_a, point_b);
        (point_a, point_b, dot3(delta, delta))
    };
    let mut best_s = 0.0;
    let mut best_t = 0.0;
    let mut best_squared = f64::INFINITY;
    for &(s, t) in &candidates {
        let (_, _, squared) = evaluate(s, t);
        if !squared.is_finite() {
            continue;
        }
        let better = match squared.total_cmp(&best_squared) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Equal => {
                s.total_cmp(&best_s) == std::cmp::Ordering::Less
                    || (s.total_cmp(&best_s) == std::cmp::Ordering::Equal
                        && t.total_cmp(&best_t) == std::cmp::Ordering::Less)
            }
            std::cmp::Ordering::Greater => false,
        };
        if better {
            best_s = s;
            best_t = t;
            best_squared = squared;
        }
    }
    let (point_a, point_b, _) = evaluate(best_s, best_t);
    let distance = norm3(sub3(point_b, point_a));
    SegmentClosest3 {
        point_a,
        point_b,
        s: best_s,
        t: best_t,
        distance,
    }
}

/// Euclidean distance between two segments.
#[must_use]
pub fn segment_segment_distance_3d(a0: [f64; 3], a1: [f64; 3], b0: [f64; 3], b1: [f64; 3]) -> f64 {
    closest_points_segments_3d(a0, a1, b0, b1).distance
}

/// Closest point on a capsule's core segment.
#[must_use]
pub fn closest_point_on_capsule_segment(point: [f64; 3], capsule: OrientedCapsule3) -> [f64; 3] {
    let (start, end) = capsule.endpoints();
    closest_point_on_segment_3d(point, start, end)
}

/// Signed distance from a point to a capsule surface: positive outside,
/// negative inside.
///
/// Invalid geometry returns `f64::NAN`.
#[must_use]
pub fn point_capsule_signed_distance_3d(point: [f64; 3], capsule: OrientedCapsule3) -> f64 {
    if !finite3(point) || !capsule.valid() {
        return f64::NAN;
    }
    let core = closest_point_on_capsule_segment(point, capsule);
    norm3(sub3(point, core)) - capsule.radius
}

/// Euclidean distance from a point to a capsule (zero inside); `NaN` for
/// invalid input.
#[must_use]
pub fn point_capsule_distance_3d(point: [f64; 3], capsule: OrientedCapsule3) -> f64 {
    let signed = point_capsule_signed_distance_3d(point, capsule);
    if signed.is_nan() {
        f64::NAN
    } else {
        signed.max(0.0)
    }
}

/// Closest point on the solid capsule's surface.
///
/// Outside points project radially onto the nearest endcap/cylinder; inside
/// points project outwards to the nearest surface point along the radial
/// direction (a point on the core axis uses [`canonical_perpendicular`]).
#[must_use]
pub fn closest_point_on_capsule(point: [f64; 3], capsule: OrientedCapsule3) -> [f64; 3] {
    if !finite3(point) || !capsule.valid() {
        return [f64::NAN; 3];
    }
    let core = closest_point_on_capsule_segment(point, capsule);
    let delta = sub3(point, core);
    let direction = normalize3(delta).unwrap_or_else(|| canonical_perpendicular(capsule.axis));
    add3(core, scale3(direction, capsule.radius))
}

/// Closest point on an oriented box to a world point.
#[must_use]
pub fn closest_point_on_obb(point: [f64; 3], obb: OrientedBox3D) -> [f64; 3] {
    if !finite3(point) || !obb.valid() {
        return [f64::NAN; 3];
    }
    let local = obb.world_to_local(point);
    let clamped = [
        local[0].clamp(-obb.half_extents[0], obb.half_extents[0]),
        local[1].clamp(-obb.half_extents[1], obb.half_extents[1]),
        local[2].clamp(-obb.half_extents[2], obb.half_extents[2]),
    ];
    obb.local_to_world(clamped)
}

/// Euclidean distance from a point to an oriented box (zero inside); `NaN` for
/// invalid input.
#[must_use]
pub fn point_obb_distance_3d(point: [f64; 3], obb: OrientedBox3D) -> f64 {
    if !finite3(point) || !obb.valid() {
        return f64::NAN;
    }
    norm3(sub3(point, closest_point_on_obb(point, obb)))
}

/// Ray against a capsule.
///
/// `direction` is normalized internally and may have any non-zero length.
/// Returns `(distance, outward_normal)` in world units. A ray that starts
/// inside (or on the surface of) the capsule returns the exit distance and the
/// outward normal at the exit point. Invalid input or a miss returns `None`.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn ray_capsule(
    origin: [f64; 3],
    direction: [f64; 3],
    capsule: OrientedCapsule3,
) -> Option<(f64, [f64; 3])> {
    if !capsule.valid() || !finite3(origin) || !finite3(direction) {
        return None;
    }
    let direction = normalize3(direction)?;
    let (end_a, end_b) = capsule.endpoints();
    let radius = capsule.radius;

    let sphere_interval = |center: [f64; 3]| -> Option<(f64, f64)> {
        let offset = sub3(origin, center);
        let half_b = dot3(offset, direction);
        let c = dot3(offset, offset) - radius * radius;
        let discriminant = half_b * half_b - c;
        if discriminant < 0.0 {
            return None;
        }
        let root = discriminant.sqrt();
        Some((-half_b - root, -half_b + root))
    };

    let cylinder_interval = || -> Option<(f64, f64)> {
        let axis = capsule.axis;
        let length = 2.0 * capsule.half_segment;
        let relative = sub3(origin, end_a);
        let parallel_direction = dot3(direction, axis);
        let parallel_origin = dot3(relative, axis);
        let perpendicular_origin = sub3(relative, scale3(axis, parallel_origin));
        let perpendicular_direction = sub3(direction, scale3(axis, parallel_direction));
        let quadratic_a = dot3(perpendicular_direction, perpendicular_direction);
        let quadratic_b = dot3(perpendicular_origin, perpendicular_direction);
        let quadratic_c = dot3(perpendicular_origin, perpendicular_origin) - radius * radius;
        let perpendicular_interval = if quadratic_a > 1e-18 {
            let discriminant = quadratic_b * quadratic_b - quadratic_a * quadratic_c;
            if discriminant < 0.0 {
                return None;
            }
            let root = discriminant.sqrt();
            (
                (-quadratic_b - root) / quadratic_a,
                (-quadratic_b + root) / quadratic_a,
            )
        } else if quadratic_c <= 0.0 {
            (f64::NEG_INFINITY, f64::INFINITY)
        } else {
            return None;
        };
        let slab_interval = if parallel_direction.abs() > 1e-18 {
            let first = -parallel_origin / parallel_direction;
            let second = (length - parallel_origin) / parallel_direction;
            (first.min(second), first.max(second))
        } else if (0.0..=length).contains(&parallel_origin) {
            (f64::NEG_INFINITY, f64::INFINITY)
        } else {
            return None;
        };
        let low = perpendicular_interval.0.max(slab_interval.0);
        let high = perpendicular_interval.1.min(slab_interval.1);
        (low <= high + 1e-12).then_some((low, high))
    };

    // Pieces: 0 = sphere at end_a, 1 = sphere at end_b, 2 = cylinder side.
    let mut intervals: [Option<(f64, f64)>; 3] = [None; 3];
    intervals[0] = sphere_interval(end_a);
    intervals[1] = sphere_interval(end_b);
    intervals[2] = cylinder_interval();
    let mut enter = f64::INFINITY;
    let mut exit = f64::NEG_INFINITY;
    let mut enter_piece = 0usize;
    let mut exit_piece = 0usize;
    let mut intersect_count = 0usize;
    for (piece, interval) in intervals.iter().enumerate() {
        let Some((low, high)) = *interval else {
            continue;
        };
        if high < 0.0 {
            continue;
        }
        let clipped_low = low.max(0.0);
        intersect_count += 1;
        if clipped_low < enter {
            enter = clipped_low;
            enter_piece = piece;
        }
        if high > exit {
            exit = high;
            exit_piece = piece;
        }
    }
    if intersect_count == 0 || exit < 0.0 || enter > exit + 1e-12 {
        return None;
    }

    let piece_normal = |piece: usize, time: f64| -> Option<[f64; 3]> {
        let point = add3(origin, scale3(direction, time));
        match piece {
            0 => normalize3(sub3(point, end_a)).filter(|_| true),
            1 => normalize3(sub3(point, end_b)),
            _ => {
                let axis = capsule.axis;
                let relative = sub3(point, end_a);
                let along = dot3(relative, axis).clamp(0.0, 2.0 * capsule.half_segment);
                let radial = sub3(relative, scale3(axis, along));
                normalize3(radial)
            }
        }
    };

    let (time, preferred_piece) = if enter > 0.0 {
        (enter, enter_piece)
    } else {
        (exit.max(0.0), exit_piece)
    };
    if !time.is_finite() {
        return None;
    }
    // Try the preferred piece, then the other pieces that also contain the hit
    // time (a ray may enter exactly at a cap/cylinder seam).
    let mut normal = piece_normal(preferred_piece, time);
    if normal.is_none() {
        for (piece, interval) in intervals.iter().enumerate() {
            if piece == preferred_piece {
                continue;
            }
            if let Some((low, high)) = *interval
                && time >= low - 1e-9
                && time <= high + 1e-9
                && let Some(candidate) = piece_normal(piece, time)
            {
                normal = Some(candidate);
                break;
            }
        }
    }
    let normal = normal.unwrap_or_else(|| {
        if enter > 0.0 {
            neg3(direction)
        } else {
            direction
        }
    });
    Some((time, normal))
}
