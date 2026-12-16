//! Composite primitives: local box/capsule parts, world part shapes, the
//! composite shape list and its mass properties (centre of mass and full 3x3
//! inertia tensors).
use super::{
    CONTACT_SKIN_FACTOR, CONTACT_TOLERANCE_FACTOR, MAX_PARTS_3D, OrientedComposite3dError,
};
use crate::math::{Matrix, add, dot, finite3, mat3_inv, norm, scale, sub};
use crate::oriented_3d::{
    Obb3, box_inertia_diagonal_3d, closest_point_on_obb, point_obb_distance_3d, quat_axes,
    quat_identity, quat_is_unit, quat_mul, quat_normalize, quat_rotate,
};
use crate::oriented_capsule_3d::{
    OrientedCapsule3, capsule_inertia_3d, closest_point_on_capsule, point_capsule_distance_3d,
};
use crate::rigid_3d::Aabb3;

/// Unit 3-vector normalization, or `None` for non-finite/zero input.
pub(super) fn normalize3(vector: [f64; 3]) -> Option<[f64; 3]> {
    if !finite3(vector) {
        return None;
    }
    let length = norm(vector);
    (length.is_finite() && length > 0.0).then(|| scale(vector, length.recip()))
}

/// Deterministic unit vector perpendicular to `axis`.
///
/// Picks the world coordinate axis least aligned with `axis` and normalizes the
/// projected component, with the first non-zero component positive.
pub(super) fn canonical_perpendicular(axis: [f64; 3]) -> [f64; 3] {
    let mut best = 0usize;
    let mut best_abs = axis[0].abs();
    for (index, &value) in axis.iter().enumerate().skip(1) {
        if value.abs() < best_abs {
            best_abs = value.abs();
            best = index;
        }
    }
    let mut base = [0.0; 3];
    base[best] = 1.0;
    let projection = dot(base, axis);
    let perpendicular = sub(base, scale(axis, projection));
    let normal = normalize3(perpendicular).unwrap_or([1.0, 0.0, 0.0]);
    let sign = normal
        .iter()
        .find(|value| **value != 0.0)
        .map_or(1.0, |value| if *value < 0.0 { -1.0 } else { 1.0 });
    scale(normal, sign)
}

/// Shortest-arc unit quaternion mapping body-local `+Y` onto `axis`.
///
/// The antiparallel case uses a half turn about `+X`, keeping the mapping
/// deterministic (the same convention as `oriented_capsule_3d`).
pub(super) fn quat_from_y_axis(axis: [f64; 3]) -> [f64; 4] {
    let up = [0.0, 1.0, 0.0];
    let dot_value = dot(up, axis);
    if dot_value >= 1.0 - 1e-15 {
        return quat_identity();
    }
    if dot_value <= -1.0 + 1e-15 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let cross = crate::math::cross(up, axis);
    quat_normalize([cross[0], cross[1], cross[2], 1.0 + dot_value]).unwrap_or(quat_identity())
}

/// Rotates a body-frame tensor into the world frame: `R * m * R^T`.
pub(super) fn rotate_tensor(orientation: [f64; 4], tensor: Matrix) -> Matrix {
    let axes = quat_axes(orientation);
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            let mut value = 0.0;
            for (axis, axis_vector) in axes.iter().enumerate() {
                for (other, other_vector) in axes.iter().enumerate() {
                    value += axis_vector[row] * tensor[axis][other] * other_vector[column];
                }
            }
            value
        })
    })
}

/// Applies a row-major 3x3 matrix to a vector.
pub(super) fn mat3_apply(matrix: Matrix, vector: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|row| dot(matrix[row], vector))
}

/// Parallel-axis shift `m * ((d.d) I - d d^T)` of a point mass at offset `d`.
fn parallel_axis(mass: f64, offset: [f64; 3]) -> Matrix {
    let squared = dot(offset, offset);
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            let identity = if row == column { 1.0 } else { 0.0 };
            mass * (identity * squared - offset[row] * offset[column])
        })
    })
}

/// Union of world part AABBs into a single [`Aabb3`].
fn aabb_union(parts: impl Iterator<Item = Aabb3>) -> Aabb3 {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    let mut any = false;
    for part in parts {
        any = true;
        for axis in 0..3 {
            min[axis] = min[axis].min(part.center[axis] - part.half_extents[axis]);
            max[axis] = max[axis].max(part.center[axis] + part.half_extents[axis]);
        }
    }
    if !any {
        return Aabb3 {
            center: [0.0; 3],
            half_extents: [0.0; 3],
        };
    }
    Aabb3 {
        center: std::array::from_fn(|axis| 0.5 * (min[axis] + max[axis])),
        half_extents: std::array::from_fn(|axis| 0.5 * (max[axis] - min[axis])),
    }
}

/// Local geometry of one composite part: an oriented box or an oriented
/// capsule (with `half_segment == 0` degenerating to a sphere).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CompositePartShape {
    /// Solid box with the given half extents in the part frame.
    Box { half_extents: [f64; 3] },
    /// Solid capsule whose symmetry axis is the part frame's local `+Y`.
    Capsule { half_segment: f64, radius: f64 },
}

impl CompositePartShape {
    /// Returns true for finite positive box extents or a finite non-negative
    /// capsule half segment with a finite positive radius.
    #[must_use]
    pub fn valid(self) -> bool {
        match self {
            Self::Box { half_extents } => half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0),
            Self::Capsule {
                half_segment,
                radius,
            } => {
                half_segment.is_finite()
                    && half_segment >= 0.0
                    && radius.is_finite()
                    && radius > 0.0
            }
        }
    }

    /// Smallest geometric feature: the thinnest box half extent or the capsule
    /// /sphere radius.
    #[must_use]
    pub fn min_feature(self) -> f64 {
        match self {
            Self::Box { half_extents } => half_extents[0].min(half_extents[1]).min(half_extents[2]),
            Self::Capsule { radius, .. } => radius,
        }
    }

    /// Largest geometric extent: the longest box half extent or the capsule
    /// half segment plus radius.
    #[must_use]
    pub fn max_extent(self) -> f64 {
        match self {
            Self::Box { half_extents } => half_extents[0].max(half_extents[1]).max(half_extents[2]),
            Self::Capsule {
                half_segment,
                radius,
            } => half_segment + radius,
        }
    }

    /// Radius of a sphere centred at the part centre that encloses the part.
    #[must_use]
    pub fn bounding_radius(self) -> f64 {
        match self {
            Self::Box { half_extents } => norm(half_extents),
            Self::Capsule {
                half_segment,
                radius,
            } => half_segment + radius,
        }
    }

    /// Upper bound on the rate at which the part's support radius on a fixed
    /// world axis can grow per unit angular speed while the part rotates.
    ///
    /// For a box `hx + hy + hz` bounds the derivative of
    /// `hx|a_x.n| + hy|a_y.n| + hz|a_z.n|`; for a capsule only the core segment
    /// moves (`half_segment`); a sphere is rotation invariant.
    #[must_use]
    pub fn sweep_rotation_radius(self) -> f64 {
        match self {
            Self::Box { half_extents } => half_extents[0] + half_extents[1] + half_extents[2],
            Self::Capsule { half_segment, .. } => {
                if half_segment == 0.0 {
                    0.0
                } else {
                    half_segment
                }
            }
        }
    }

    /// Local inertia diagonal about the part centre in the part frame.
    ///
    /// For a capsule the symmetry axis is local `+Y`, so the diagonal is
    /// `[perpendicular, axial, perpendicular]`.
    #[must_use]
    pub fn local_inertia_diagonal(self, mass: f64) -> [f64; 3] {
        match self {
            Self::Box { half_extents } => box_inertia_diagonal_3d(mass, half_extents),
            Self::Capsule {
                half_segment,
                radius,
            } => {
                let inertia = capsule_inertia_3d(mass, half_segment, radius);
                [inertia.perpendicular, inertia.axial, inertia.perpendicular]
            }
        }
    }

    /// Local inertia tensor about the part centre in the part frame.
    #[must_use]
    pub fn local_inertia(self, mass: f64) -> Matrix {
        let diagonal = self.local_inertia_diagonal(mass);
        [
            [diagonal[0], 0.0, 0.0],
            [0.0, diagonal[1], 0.0],
            [0.0, 0.0, diagonal[2]],
        ]
    }

    /// Builds the world shape for a part centre and unit frame orientation.
    #[must_use]
    pub fn world_shape(self, center: [f64; 3], orientation: [f64; 4]) -> CompositeWorldShape {
        match self {
            Self::Box { half_extents } => {
                CompositeWorldShape::Box(Obb3::new(center, half_extents, orientation))
            }
            Self::Capsule {
                half_segment,
                radius,
            } => {
                if half_segment == 0.0 {
                    CompositeWorldShape::Sphere { center, radius }
                } else {
                    let axis = normalize3(quat_rotate(orientation, [0.0, 1.0, 0.0]))
                        .unwrap_or([0.0, 1.0, 0.0]);
                    CompositeWorldShape::Capsule(OrientedCapsule3 {
                        center,
                        axis,
                        half_segment,
                        radius,
                    })
                }
            }
        }
    }
}

/// One local part of a composite: geometry, local pose, mass and per-part
/// materials.
///
/// `local_offset` is the part centre in the composite body frame;
/// `local_orientation` maps the part frame into the body frame (`[x, y, z, w]`,
/// unit length). A capsule's symmetry axis is its local `+Y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositePart {
    pub shape: CompositePartShape,
    pub local_offset: [f64; 3],
    pub local_orientation: [f64; 4],
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
}

impl CompositePart {
    /// Builds an oriented box part, normalizing `local_orientation`.
    ///
    /// # Errors
    /// Rejects non-finite or zero orientation, non-positive/non-finite extents,
    /// non-positive/non-finite mass and out-of-range materials.
    pub fn boxed(
        local_offset: [f64; 3],
        local_orientation: [f64; 4],
        half_extents: [f64; 3],
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedComposite3dError> {
        let local_orientation =
            quat_normalize(local_orientation).ok_or(OrientedComposite3dError::InvalidBody)?;
        let part = Self {
            shape: CompositePartShape::Box { half_extents },
            local_offset,
            local_orientation,
            mass,
            restitution,
            friction,
        };
        if part.valid() {
            Ok(part)
        } else {
            Err(OrientedComposite3dError::InvalidBody)
        }
    }

    /// Builds an axis-aligned box part (identity local orientation).
    ///
    /// # Errors
    /// Same validation as [`CompositePart::boxed`].
    pub fn box_at(
        local_offset: [f64; 3],
        half_extents: [f64; 3],
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedComposite3dError> {
        Self::boxed(
            local_offset,
            quat_identity(),
            half_extents,
            mass,
            restitution,
            friction,
        )
    }

    /// Builds an oriented capsule part, normalizing `local_orientation`.
    ///
    /// # Errors
    /// Rejects non-finite or zero orientation, a negative/non-finite half
    /// segment, non-positive/non-finite radius or mass and out-of-range
    /// materials.
    pub fn capsule(
        local_offset: [f64; 3],
        local_orientation: [f64; 4],
        half_segment: f64,
        radius: f64,
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedComposite3dError> {
        let local_orientation =
            quat_normalize(local_orientation).ok_or(OrientedComposite3dError::InvalidBody)?;
        let part = Self {
            shape: CompositePartShape::Capsule {
                half_segment,
                radius,
            },
            local_offset,
            local_orientation,
            mass,
            restitution,
            friction,
        };
        if part.valid() {
            Ok(part)
        } else {
            Err(OrientedComposite3dError::InvalidBody)
        }
    }

    /// Builds a capsule part whose symmetry axis is body-local `+Y`.
    ///
    /// # Errors
    /// Same validation as [`CompositePart::capsule`].
    pub fn capsule_at(
        local_offset: [f64; 3],
        half_segment: f64,
        radius: f64,
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, OrientedComposite3dError> {
        Self::capsule(
            local_offset,
            quat_identity(),
            half_segment,
            radius,
            mass,
            restitution,
            friction,
        )
    }

    /// Returns true for valid finite geometry, a unit local orientation, a
    /// finite non-negative mass with finite inverse (when positive), valid
    /// materials and finite positive part inertia for positive mass.
    #[must_use]
    pub fn valid(&self) -> bool {
        let material_ok = self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0;
        let mass_ok = self.mass.is_finite()
            && self.mass >= 0.0
            && (self.mass == 0.0 || self.mass.recip().is_finite());
        let inertia_ok = self
            .shape
            .local_inertia_diagonal(self.mass)
            .iter()
            .all(|value| value.is_finite() && *value >= 0.0 && (self.mass == 0.0 || *value > 0.0));
        self.shape.valid()
            && finite3(self.local_offset)
            && quat_is_unit(self.local_orientation)
            && mass_ok
            && material_ok
            && inertia_ok
    }

    /// World-space part shape for a body pose (`center` and unit orientation).
    #[must_use]
    pub fn world_shape(
        &self,
        body_center: [f64; 3],
        body_orientation: [f64; 4],
    ) -> CompositeWorldShape {
        let center = add(
            body_center,
            quat_rotate(body_orientation, self.local_offset),
        );
        let orientation = quat_mul(body_orientation, self.local_orientation);
        self.shape.world_shape(center, orientation)
    }

    /// Part-frame inertia tensor about the part's own centre.
    #[must_use]
    pub fn inertia_local(&self) -> Matrix {
        self.shape.local_inertia(self.mass)
    }
}

/// World-space shape of one composite part or collision target.
///
/// A sphere is represented by [`CompositeWorldShape::Sphere`]; physically it is
/// a capsule with `half_segment == 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CompositeWorldShape {
    /// Oriented box.
    Box(Obb3),
    /// Oriented capsule (symmetry axis local `+Y`).
    Capsule(OrientedCapsule3),
    /// Sphere centred at `center`.
    Sphere { center: [f64; 3], radius: f64 },
}

impl CompositeWorldShape {
    /// Sphere shape helper.
    #[must_use]
    pub const fn sphere(center: [f64; 3], radius: f64) -> Self {
        Self::Sphere { center, radius }
    }

    /// Returns true for finite, positive, unit-oriented geometry.
    #[must_use]
    pub fn valid(self) -> bool {
        match self {
            Self::Box(obb) => obb.valid(),
            Self::Capsule(capsule) => capsule.valid(),
            Self::Sphere { center, radius } => {
                finite3(center) && radius.is_finite() && radius > 0.0
            }
        }
    }

    /// Axis-aligned bounds enclosing the shape.
    #[must_use]
    pub fn aabb(self) -> Aabb3 {
        match self {
            Self::Box(obb) => obb.aabb(),
            Self::Capsule(capsule) => {
                let (center, half_extents) = capsule.aabb();
                Aabb3 {
                    center,
                    half_extents,
                }
            }
            Self::Sphere { center, radius } => Aabb3 {
                center,
                half_extents: [radius; 3],
            },
        }
    }

    /// Closest point on the shape: clamped inside a box, projected to the
    /// boundary for capsules and spheres.
    #[must_use]
    pub fn closest_point(self, point: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Box(obb) => closest_point_on_obb(point, obb),
            Self::Capsule(capsule) => closest_point_on_capsule(point, capsule),
            Self::Sphere { center, radius } => {
                if !finite3(point) || !center.iter().all(|value| value.is_finite()) {
                    return [f64::NAN; 3];
                }
                let delta = sub(point, center);
                let distance = norm(delta);
                if distance > 0.0 {
                    add(center, scale(delta, radius / distance))
                } else {
                    add(center, [radius, 0.0, 0.0])
                }
            }
        }
    }

    /// Euclidean distance from a point to the solid shape (zero inside).
    #[must_use]
    pub fn distance(self, point: [f64; 3]) -> f64 {
        match self {
            Self::Box(obb) => point_obb_distance_3d(point, obb),
            Self::Capsule(capsule) => point_capsule_distance_3d(point, capsule),
            Self::Sphere { center, radius } => {
                if !finite3(point) || !finite3(center) || !radius.is_finite() || radius <= 0.0 {
                    return f64::NAN;
                }
                (norm(sub(point, center)) - radius).max(0.0)
            }
        }
    }

    /// Support radius of the shape on a unit world axis.
    #[must_use]
    pub fn support(self, axis: [f64; 3]) -> f64 {
        match self {
            Self::Box(obb) => {
                let axes = obb.axes();
                let half = obb.half_extents;
                half[0] * dot(axes[0], axis).abs()
                    + half[1] * dot(axes[1], axis).abs()
                    + half[2] * dot(axes[2], axis).abs()
            }
            Self::Capsule(capsule) => {
                capsule.half_segment * dot(capsule.axis, axis).abs() + capsule.radius
            }
            Self::Sphere { radius, .. } => radius,
        }
    }

    /// Candidate shape axes (box face normals or capsule symmetry axis).
    pub(super) fn axes(self) -> [[f64; 3]; 3] {
        match self {
            Self::Box(obb) => obb.axes(),
            Self::Capsule(capsule) => [capsule.axis, [0.0; 3], [0.0; 3]],
            Self::Sphere { .. } => [[0.0; 3]; 3],
        }
    }

    /// Number of meaningful axes returned by [`CompositeWorldShape::axes`].
    pub(super) fn axis_count(self) -> usize {
        match self {
            Self::Box(_) => 3,
            Self::Capsule(_) => 1,
            Self::Sphere { .. } => 0,
        }
    }

    /// Smallest feature size of the shape.
    #[must_use]
    pub fn min_feature(self) -> f64 {
        match self {
            Self::Box(obb) => obb.half_extents[0]
                .min(obb.half_extents[1])
                .min(obb.half_extents[2]),
            Self::Capsule(capsule) => capsule.radius,
            Self::Sphere { radius, .. } => radius,
        }
    }

    /// Largest extent of the shape.
    #[must_use]
    pub fn max_extent(self) -> f64 {
        match self {
            Self::Box(obb) => obb
                .half_extents
                .iter()
                .fold(0.0_f64, |best, value| best.max(*value)),
            Self::Capsule(capsule) => capsule.half_segment + capsule.radius,
            Self::Sphere { radius, .. } => radius,
        }
    }

    /// Rotation support-growth radius used by conservative sweeps.
    pub(super) fn sweep_rotation_radius(self) -> f64 {
        match self {
            Self::Box(obb) => obb.half_extents[0] + obb.half_extents[1] + obb.half_extents[2],
            Self::Capsule(capsule) => capsule.half_segment,
            Self::Sphere { .. } => 0.0,
        }
    }
}

/// Contact tolerance for two world part shapes: size-relative base tolerance
/// over the larger extent plus the thinner participant's contact skin.
pub(super) fn part_pair_tolerance(a: CompositeWorldShape, b: CompositeWorldShape) -> f64 {
    let max_extent = a.max_extent().max(b.max_extent());
    let min_feature = a.min_feature().min(b.min_feature());
    (CONTACT_TOLERANCE_FACTOR * max_extent.max(1.0)).max(CONTACT_SKIN_FACTOR * min_feature)
}

/// Near-contact band for a pair: the smaller of the two smallest features,
/// never below the pair's contact tolerance so a near-contact pair always
/// covers every contact that the discrete pass could report.
pub(super) fn part_pair_band(a: CompositeWorldShape, b: CompositeWorldShape) -> f64 {
    a.min_feature()
        .min(b.min_feature())
        .max(part_pair_tolerance(a, b))
}

/// Ordered local parts of one composite plus derived mass properties.
///
/// Parts are validated on construction; the list order is the deterministic
/// contact order. Masses may be zero for static-only geometry; dynamic bodies
/// additionally require positive total mass and an invertible inertia tensor.
#[derive(Clone, Debug, PartialEq)]
pub struct CompositeShape {
    pub parts: Vec<CompositePart>,
}

impl CompositeShape {
    /// Validates and builds a composite shape.
    ///
    /// # Errors
    /// Returns [`OrientedComposite3dError::Capacity`] for more than
    /// [`MAX_PARTS_3D`] parts and [`OrientedComposite3dError::InvalidBody`] for
    /// an empty part list or any invalid part.
    pub fn new(parts: Vec<CompositePart>) -> Result<Self, OrientedComposite3dError> {
        if parts.len() > MAX_PARTS_3D {
            return Err(OrientedComposite3dError::Capacity);
        }
        let shape = Self { parts };
        if shape.geometry_valid() {
            Ok(shape)
        } else {
            Err(OrientedComposite3dError::InvalidBody)
        }
    }

    /// Number of parts.
    #[must_use]
    pub fn part_count(&self) -> usize {
        self.parts.len()
    }

    /// Returns true for a non-empty bounded part list with valid geometry,
    /// materials and finite mass/inertia contributions.
    #[must_use]
    pub fn geometry_valid(&self) -> bool {
        !self.parts.is_empty()
            && self.parts.len() <= MAX_PARTS_3D
            && self.parts.iter().all(CompositePart::valid)
            && {
                let total = self.total_mass();
                total.is_finite() && total >= 0.0 && (total == 0.0 || total.recip().is_finite())
            }
            && finite3(self.center_of_mass_local())
            && self
                .inertia_local_about_com()
                .iter()
                .flatten()
                .all(|value| value.is_finite())
            && self.bounding_radius_about_com().is_finite()
    }

    /// Full dynamic validity: geometry plus positive total mass and an
    /// invertible inertia tensor.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.geometry_valid()
            && self.total_mass() > 0.0
            && self.bounding_radius_about_com() > 0.0
            && self
                .inverse_inertia_local()
                .is_some_and(|inverse| inverse.iter().flatten().all(|value| value.is_finite()))
    }

    /// Total mass (sum of part masses).
    #[must_use]
    pub fn total_mass(&self) -> f64 {
        self.parts.iter().map(|part| part.mass).sum()
    }

    /// Mass-weighted centre of mass in the body frame.
    #[must_use]
    pub fn center_of_mass_local(&self) -> [f64; 3] {
        let total = self.total_mass();
        if !(total.is_finite() && total > 0.0) {
            return [0.0; 3];
        }
        let mut weighted = [0.0; 3];
        for part in &self.parts {
            for axis in 0..3 {
                weighted[axis] += part.mass * part.local_offset[axis];
            }
        }
        scale(weighted, total.recip())
    }

    /// Full 3x3 inertia tensor about the centre of mass in the body frame.
    ///
    /// Each part contributes its own centre inertia rotated into the body frame
    /// plus the parallel-axis shift `m * ((d.d) I - d d^T)` with
    /// `d = local_offset - com`.
    #[must_use]
    pub fn inertia_local_about_com(&self) -> Matrix {
        let com = self.center_of_mass_local();
        let mut inertia = [[0.0; 3]; 3];
        for part in &self.parts {
            let diagonal = part.shape.local_inertia_diagonal(part.mass);
            let rotated = rotate_local_diagonal(diagonal, part.local_orientation);
            let shift = parallel_axis(part.mass, sub(part.local_offset, com));
            for row in 0..3 {
                for column in 0..3 {
                    inertia[row][column] += rotated[row][column] + shift[row][column];
                }
            }
        }
        inertia
    }

    /// Full 3x3 inertia tensor about the body-frame origin in the body frame
    /// (`I_com + M * ((c.c) I - c c^T)`).
    #[must_use]
    pub fn inertia_local_about_origin(&self) -> Matrix {
        let com = self.center_of_mass_local();
        let inertia = self.inertia_local_about_com();
        let shift = parallel_axis(self.total_mass(), com);
        std::array::from_fn(|row| {
            std::array::from_fn(|column| inertia[row][column] + shift[row][column])
        })
    }

    /// Inverse of [`CompositeShape::inertia_local_about_com`], if invertible.
    #[must_use]
    pub fn inverse_inertia_local(&self) -> Option<Matrix> {
        let inverse = mat3_inv(self.inertia_local_about_com(), 0.0)?;
        inverse
            .iter()
            .flatten()
            .all(|value| value.is_finite())
            .then_some(inverse)
    }

    /// Radius of the smallest sphere centred at the centre of mass that
    /// encloses every part.
    #[must_use]
    pub fn bounding_radius_about_com(&self) -> f64 {
        let com = self.center_of_mass_local();
        self.parts.iter().fold(0.0_f64, |best, part| {
            let offset = norm(sub(part.local_offset, com));
            best.max(offset + part.shape.bounding_radius())
        })
    }

    /// Axis-aligned bounds of the parts in the body frame.
    #[must_use]
    pub fn local_aabb(&self) -> Aabb3 {
        aabb_union(
            self.parts
                .iter()
                .map(|part| part.world_shape([0.0; 3], quat_identity()).aabb()),
        )
    }

    /// World shape of one part for a body pose.
    #[must_use]
    pub fn world_part(
        &self,
        index: usize,
        body_center: [f64; 3],
        body_orientation: [f64; 4],
    ) -> Option<CompositeWorldShape> {
        self.parts
            .get(index)
            .map(|part| part.world_shape(body_center, body_orientation))
    }

    /// All world part shapes for a body pose, in part order.
    #[must_use]
    pub fn world_parts(
        &self,
        body_center: [f64; 3],
        body_orientation: [f64; 4],
    ) -> Vec<CompositeWorldShape> {
        self.parts
            .iter()
            .map(|part| part.world_shape(body_center, body_orientation))
            .collect()
    }
}

/// Rotates a local diagonal tensor into the body frame: `R diag R^T`.
fn rotate_local_diagonal(diagonal: [f64; 3], orientation: [f64; 4]) -> Matrix {
    let axes = quat_axes(orientation);
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            let mut value = 0.0;
            for (axis, axis_vector) in axes.iter().enumerate() {
                value += axis_vector[row] * diagonal[axis] * axis_vector[column];
            }
            value
        })
    })
}
