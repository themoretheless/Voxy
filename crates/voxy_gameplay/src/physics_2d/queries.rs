//! 2D scene queries: raycasts, overlap probes and swept casts against
//! axis-aligned or oriented static/dynamic boxes.
//!
//! Query shapes stay axis-aligned boxes or circles; oriented targets use
//! ray/OBB slabs, exact AABB/OBB and circle/OBB distances, swept SAT for box
//! sweeps and a local-frame rounded-box sweep for circles. Axis-aligned targets
//! (`angle == 0`) keep the original AABB paths, tolerances and tie-breaks.
use super::*;
use physics::oriented_2d::{
    Obb2, aabb_obb_distance_2d, point_obb_distance_2d, ray_obb_2d, rotation_axes,
    sweep_box_against_obb, sweep_circle_against_obb,
};

/// 2D raycast target category.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ray2dTarget {
    Static,
    Body(NodeId),
}

/// Closest 2D ray hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raycast2dHit {
    pub target: Ray2dTarget,
    pub owner: Option<NodeId>,
    pub distance: f64,
    pub normal: [f64; 2],
    pub point: [f64; 2],
}

/// One shape overlapping a 2D overlap query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlap2dHit {
    pub target: Ray2dTarget,
    pub owner: Option<NodeId>,
}

/// Earliest hit of a 2D swept shape query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast2dHit {
    pub target: Ray2dTarget,
    pub owner: Option<NodeId>,
    /// Earliest contact fraction in `0..=1`; `0` means initial overlap or
    /// contact within the border tolerance band.
    pub fraction: f64,
    /// Unit outward normal of the hit target pointing toward the moving shape.
    pub normal: [f64; 2],
    /// Closest point of the target collider (AABB or oriented box) to the
    /// moving shape centre at impact.
    pub point: [f64; 2],
}

/// Relative border tolerance `64 * f64::EPSILON`, scaled by the largest
/// coordinate or extent in a pair. It is the relative constant used by the 3D
/// overlap queries and absorbs f64 rounding at an exact touch. The tolerance
/// is f64-relative only: it does not absorb f32 authoring or scene-transform
/// quantization, and extreme scales saturate to finite values.
const OVERLAP_TOLERANCE: f64 = 64.0 * f64::EPSILON;

/// Absolute fraction tie band for swept casts: positive candidates within
/// `64 * f64::EPSILON` in fraction are treated as tied, keeping the earlier
/// target in static-then-dynamic/storage order. An initial fraction-0 hit
/// always beats a positive fraction.
const FRACTION_TIE_TOLERANCE: f64 = 64.0 * f64::EPSILON;

/// Largest accepted magnitude for a query centre component, a query geometry
/// magnitude (half extent or radius) or a sweep displacement component. It
/// matches the `1e6` bound used by the 3D overlap queries and
/// `support::queries`, keeping the relative tolerance band finite.
const MAX_OVERLAP_MAGNITUDE: f64 = 1e6;

/// Largest number of hits an overlap query may request.
const MAX_OVERLAP_RESULTS: usize = 4096;

fn valid_overlap_center(center: [f64; 2]) -> bool {
    center
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MAX_OVERLAP_MAGNITUDE)
}

fn valid_overlap_request(center: [f64; 2], max_results: usize) -> bool {
    valid_overlap_center(center) && (1..=MAX_OVERLAP_RESULTS).contains(&max_results)
}

fn valid_overlap_extent(value: f64) -> bool {
    value.is_finite() && value > 0.0 && value <= MAX_OVERLAP_MAGNITUDE
}

fn valid_sweep_displacement(displacement: [f64; 2]) -> bool {
    displacement
        .iter()
        .all(|value| value.is_finite() && value.abs() <= MAX_OVERLAP_MAGNITUDE)
}

fn valid_sweep_reach(center: [f64; 2], displacement: [f64; 2]) -> bool {
    center
        .iter()
        .zip(displacement)
        .all(|(position, offset)| (position + offset).is_finite())
}

/// Query shape for the 2D overlap family: an axis-aligned box or a circle
/// tested against the static/dynamic box colliders (axis-aligned or oriented).
/// 2D has no circle colliders.
#[derive(Clone, Copy)]
enum OverlapShape {
    Box {
        center: [f64; 2],
        half_extents: [f64; 2],
    },
    Circle {
        center: [f64; 2],
        radius: f64,
    },
}

impl OverlapShape {
    fn scale(self) -> f64 {
        match self {
            Self::Box {
                center,
                half_extents,
            } => box_scale(center, half_extents),
            Self::Circle { center, radius } => circle_scale(center, radius),
        }
    }

    fn overlaps_target(self, center: [f64; 2], half_extents: [f64; 2], angle: f64) -> bool {
        let tolerance = pair_tolerance(
            self.scale(),
            oriented_box_scale(center, half_extents, angle),
        );
        match self {
            Self::Box {
                center: query_center,
                half_extents: query_half,
            } => {
                if angle == 0.0 {
                    aabb_aabb_distance_2d(query_center, query_half, center, half_extents)
                        <= tolerance
                } else {
                    aabb_obb_distance_2d(query_center, query_half, center, half_extents, angle)
                        <= tolerance
                }
            }
            Self::Circle {
                center: query_center,
                radius,
            } => {
                if angle == 0.0 {
                    circle_aabb_distance_2d(query_center, center, half_extents)
                        <= radius + tolerance
                } else {
                    let target = Obb2::new(center, half_extents, angle);
                    point_obb_distance_2d(query_center, target) <= radius + tolerance
                }
            }
        }
    }
}

/// Moving shape for the 2D swept cast family. A box sweeps its AABB; a circle
/// sweeps a radius around its centre. Both are tested against the
/// static/dynamic box collider family (axis-aligned or oriented); 2D has no
/// circle colliders. Oriented targets use swept SAT for boxes and a local-frame
/// rounded-box sweep for circles.
#[derive(Clone, Copy)]
enum SweepShape {
    Box {
        center: [f64; 2],
        half_extents: [f64; 2],
        displacement: [f64; 2],
    },
    Circle {
        center: [f64; 2],
        radius: f64,
        displacement: [f64; 2],
    },
}

impl SweepShape {
    fn center(self) -> [f64; 2] {
        match self {
            Self::Box { center, .. } | Self::Circle { center, .. } => center,
        }
    }

    fn displacement(self) -> [f64; 2] {
        match self {
            Self::Box { displacement, .. } | Self::Circle { displacement, .. } => displacement,
        }
    }

    fn end(self) -> [f64; 2] {
        let center = self.center();
        let displacement = self.displacement();
        [center[0] + displacement[0], center[1] + displacement[1]]
    }

    /// Largest coordinate or extent reached by the moving shape, combined
    /// with the target scale by `pair_tolerance`.
    fn scale(self) -> f64 {
        let start = self.center();
        let end = self.end();
        match self {
            Self::Box { half_extents, .. } => {
                box_scale(start, half_extents).max(box_scale(end, half_extents))
            }
            Self::Circle { radius, .. } => {
                circle_scale(start, radius).max(circle_scale(end, radius))
            }
        }
    }

    /// Minkowski core half extents for a target AABB. A box's sweep core adds
    /// the moving half extents; a circle's core is the target itself and the
    /// circle radius becomes the rounded inflation.
    fn core_half(self, target_half: [f64; 2]) -> [f64; 2] {
        match self {
            Self::Box { half_extents, .. } => [
                half_extents[0] + target_half[0],
                half_extents[1] + target_half[1],
            ],
            Self::Circle { .. } => target_half,
        }
    }

    fn exact_radius(self) -> f64 {
        match self {
            Self::Box { .. } => 0.0,
            Self::Circle { radius, .. } => radius,
        }
    }

    fn tolerance_radius(self, tolerance: f64) -> f64 {
        match self {
            Self::Box { .. } => tolerance,
            Self::Circle { radius, .. } => radius + tolerance,
        }
    }

    fn contact_normal(
        self,
        impact_center: [f64; 2],
        target_center: [f64; 2],
        target_half: [f64; 2],
        tolerance: f64,
    ) -> [f64; 2] {
        match self {
            Self::Box { half_extents, .. } => box_contact_normal(
                impact_center,
                target_center,
                target_half,
                half_extents,
                tolerance,
            ),
            Self::Circle { .. } => circle_contact_normal(impact_center, target_center, target_half),
        }
    }
}

impl Scene2dPhysics {
    /// Casts a 2D ray against static and dynamic boxes (axis-aligned or
    /// Z-rotated). Axis-aligned targets use the original AABB slab path;
    /// oriented targets use a ray/OBB slab test in the box's local frame.
    /// # Errors
    /// Rejects nonfinite origin/direction, zero direction or a nonpositive budget.
    pub fn raycast(
        &self,
        origin: [f64; 2],
        direction: [f64; 2],
        max_distance: f64,
    ) -> Result<Option<Raycast2dHit>, GameplayError> {
        if !origin
            .iter()
            .chain(direction.iter())
            .all(|value| value.is_finite())
            || !max_distance.is_finite()
            || max_distance <= 0.0
        {
            return Err("invalid 2D ray".into());
        }
        let largest = direction[0].abs().max(direction[1].abs());
        if largest == 0. {
            return Err("invalid 2D ray".into());
        }
        let direction = direction.map(|x| x / largest);
        let length = libm::hypot(direction[0], direction[1]);
        let direction = direction.map(|x| x / length);
        let mut best: Option<Raycast2dHit> = None;
        for (index, floor) in self.statics.iter().enumerate() {
            let hit = if floor.angle == 0.0 {
                ray_aabb_2d(origin, direction, floor.center, floor.half_extents)
            } else {
                ray_obb_2d(
                    origin,
                    direction,
                    floor.center,
                    floor.half_extents,
                    floor.angle,
                )
            };
            if let Some((distance, normal)) = hit {
                consider_2d(
                    &mut best,
                    Ray2dTarget::Static,
                    self.static_owners.get(index).copied(),
                    distance,
                    normal,
                    origin,
                    direction,
                    max_distance,
                );
            }
        }
        for scene_body in &self.bodies {
            let body = &scene_body.body;
            let hit = if body.angle == 0.0 {
                ray_aabb_2d(origin, direction, body.center, body.half_extents)
            } else {
                ray_obb_2d(
                    origin,
                    direction,
                    body.center,
                    body.half_extents,
                    body.angle,
                )
            };
            if let Some((distance, normal)) = hit {
                consider_2d(
                    &mut best,
                    Ray2dTarget::Body(scene_body.owner),
                    Some(scene_body.owner),
                    distance,
                    normal,
                    origin,
                    direction,
                    max_distance,
                );
            }
        }
        Ok(best)
    }

    /// Returns unique bodies whose closed volume overlaps an axis-aligned
    /// query box centred at `center` with `half_extents`.
    ///
    /// The 2D collider family is boxes: static floors and dynamic bodies, each
    /// axis-aligned or Z-rotated; circles are query shapes, not colliders.
    /// Against an axis-aligned target the metric is the exact closed AABB
    /// distance; against an oriented target it is the exact closed
    /// AABB-to-OBB distance (zero inside). A pair overlaps when that distance
    /// is at most the border tolerance `64 * f64::EPSILON` times the largest
    /// coordinate or extent involved, saturated so the tolerance stays finite.
    /// Touching shapes therefore count, while a positive separation beyond that
    /// tolerance does not. The tolerance is f64-relative: it absorbs f64
    /// rounding at an exact touch, but it does not absorb f32 authoring or
    /// scene-transform quantization, so an f32-derived gap above the band (for
    /// example a 1e-9 gap at unit scale) is reported as a miss.
    ///
    /// Results are deterministic: static floors first, then dynamic bodies,
    /// each in build/storage order. Each unique `(target, owner)` pair is
    /// reported at its first matching shape, and the list is capped at
    /// `max_results` hits. Geometry is the sampled solver state: dynamic body
    /// centres and stored oriented boxes (zero-angle bodies use the original
    /// AABB paths/tolerances). The query mutates neither physics nor scene state.
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, each half extent `0 < h <= 1e6`, and
    /// `max_results` must be in `1..=4096`.
    pub fn overlap_box(
        &self,
        center: [f64; 2],
        half_extents: [f64; 2],
        max_results: usize,
    ) -> Result<Vec<Overlap2dHit>, GameplayError> {
        if !valid_overlap_request(center, max_results)
            || !half_extents
                .iter()
                .all(|value| valid_overlap_extent(*value))
        {
            return Err("invalid 2D overlap query".into());
        }
        Ok(self.collect_overlaps(
            OverlapShape::Box {
                center,
                half_extents,
            },
            max_results,
        ))
    }

    /// Returns unique bodies whose closed volume overlaps a 2D circle.
    ///
    /// The 2D collider family is boxes (axis-aligned or oriented); circles are
    /// query shapes, not colliders. Against oriented targets the metric is the
    /// exact circle-to-OBB distance. Contact, containment, tolerance, ordering,
    /// deduplication, cap and state semantics match
    /// [`Scene2dPhysics::overlap_box`].
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, `0 < radius <= 1e6`, and `max_results` must be
    /// in `1..=4096`.
    pub fn overlap_circle(
        &self,
        center: [f64; 2],
        radius: f64,
        max_results: usize,
    ) -> Result<Vec<Overlap2dHit>, GameplayError> {
        if !valid_overlap_request(center, max_results) || !valid_overlap_extent(radius) {
            return Err("invalid 2D overlap query".into());
        }
        Ok(self.collect_overlaps(OverlapShape::Circle { center, radius }, max_results))
    }

    fn collect_overlaps(&self, query: OverlapShape, max_results: usize) -> Vec<Overlap2dHit> {
        let mut hits = Vec::new();
        for (index, floor) in self.statics.iter().enumerate() {
            if hits.len() >= max_results {
                break;
            }
            push_overlap_2d(
                &mut hits,
                max_results,
                Ray2dTarget::Static,
                self.static_owners.get(index).copied(),
                query.overlaps_target(floor.center, floor.half_extents, floor.angle),
            );
        }
        for scene_body in &self.bodies {
            if hits.len() >= max_results {
                break;
            }
            let body = &scene_body.body;
            push_overlap_2d(
                &mut hits,
                max_results,
                Ray2dTarget::Body(scene_body.owner),
                Some(scene_body.owner),
                query.overlaps_target(body.center, body.half_extents, body.angle),
            );
        }
        hits
    }

    /// Sweeps an axis-aligned box from `center` by `displacement` against
    /// static floors and dynamic boxes (axis-aligned or oriented) and returns
    /// the earliest hit.
    ///
    /// The moving box is centred at `center + t * displacement` for
    /// `t` in `0..=1`. The 2D collider family is boxes only; circles are query
    /// shapes, not colliders. Axis-aligned targets use the original rounded-box
    /// sweep path. Oriented targets use swept SAT: `normal` is the SAT face
    /// normal pointing from the target toward the moving box (a corner contact
    /// reports the chosen face axis instead of a radial corner normal) and
    /// `point` is the closest point of the oriented target box. Contact within the shared border
    /// tolerance `64 * f64::EPSILON` times the largest coordinate or extent
    /// reached (saturated finite) counts as a hit. Exact geometric contact is
    /// reported at its exact fraction; a motion that misses exact contact but
    /// passes within the tolerance band, or ends within it, reports the
    /// earliest band contact instead. `normal` is the unit outward target
    /// normal pointing toward the moving box: an axis face normal for face
    /// contacts, and the radial direction from the target corner to the
    /// moving centre for corner contacts. `point` is the closest point of the
    /// target AABB to the moving centre at impact.
    ///
    /// Initial overlap or contact within the tolerance band at `t = 0`
    /// returns `fraction = 0.0` immediately with a deterministic normal, even
    /// when the displacement moves away: face contacts use the face normal,
    /// corner contacts use the radial direction from the target corner,
    /// interior overlaps use the minimum-penetration axis with ties preferring
    /// `+x`. A zero displacement is a stationary overlap probe: it returns the
    /// first target overlapping within tolerance at `fraction = 0.0`, or
    /// `None` when clear.
    ///
    /// Targets are visited as static floors in build order, then dynamic
    /// bodies in build/storage order. The smallest fraction wins; an initial
    /// fraction-0 hit always beats a positive fraction, and positive fractions
    /// within `64 * f64::EPSILON` are treated as tied and keep the earlier
    /// target. Dynamic geometry is the sampled solver state. The query mutates
    /// neither physics nor scene state.
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, each half extent `0 < h <= 1e6`, each displacement
    /// component `|d| <= 1e6`, and the swept reach `center + displacement`
    /// must stay finite (`<= 2e6` per component). Errors never change state.
    pub fn sweep_box(
        &self,
        center: [f64; 2],
        half_extents: [f64; 2],
        displacement: [f64; 2],
    ) -> Result<Option<Cast2dHit>, GameplayError> {
        if !valid_overlap_center(center)
            || !half_extents
                .iter()
                .all(|value| valid_overlap_extent(*value))
            || !valid_sweep_displacement(displacement)
            || !valid_sweep_reach(center, displacement)
        {
            return Err("invalid 2D sweep".into());
        }
        Ok(self.sweep_targets(SweepShape::Box {
            center,
            half_extents,
            displacement,
        }))
    }

    /// Sweeps a circle from `center` by `displacement` against static floors
    /// and dynamic boxes (axis-aligned or oriented) and returns the earliest
    /// hit.
    ///
    /// The moving circle is centred at `center + t * displacement` for
    /// `t` in `0..=1`. The 2D collider family is boxes only: circles are query
    /// shapes, not colliders. Contact, `point`, ordering, tie-break, initial
    /// overlap, zero-displacement, state and tolerance semantics match
    /// [`Scene2dPhysics::sweep_box`]. `normal` is the radial direction from the
    /// target's closest contact feature to the moving circle centre (or the
    /// target's nearest face normal when the centre is inside or on the
    /// target at `t = 0`). Oriented targets are swept in their local frame
    /// against the rounded box, then the normal and point are rotated back.
    /// # Errors
    /// Rejects nonfinite or out-of-range inputs: each centre component must
    /// satisfy `|c| <= 1e6`, `0 < radius <= 1e6`, each displacement component
    /// `|d| <= 1e6`, and the swept reach `center + displacement` must stay
    /// finite (`<= 2e6` per component). Errors never change state.
    pub fn sweep_circle(
        &self,
        center: [f64; 2],
        radius: f64,
        displacement: [f64; 2],
    ) -> Result<Option<Cast2dHit>, GameplayError> {
        if !valid_overlap_center(center)
            || !valid_overlap_extent(radius)
            || !valid_sweep_displacement(displacement)
            || !valid_sweep_reach(center, displacement)
        {
            return Err("invalid 2D sweep".into());
        }
        Ok(self.sweep_targets(SweepShape::Circle {
            center,
            radius,
            displacement,
        }))
    }

    fn sweep_targets(&self, query: SweepShape) -> Option<Cast2dHit> {
        let mut best: Option<Cast2dHit> = None;
        for (index, floor) in self.statics.iter().enumerate() {
            let candidate = if floor.angle == 0.0 {
                sweep_candidate(query, floor.center, floor.half_extents)
            } else {
                sweep_candidate_oriented(query, floor.center, floor.half_extents, floor.angle)
            };
            if let Some((fraction, normal, point)) = candidate {
                consider_sweep_hit(
                    &mut best,
                    Cast2dHit {
                        target: Ray2dTarget::Static,
                        owner: self.static_owners.get(index).copied(),
                        fraction,
                        normal,
                        point,
                    },
                );
                if best.is_some_and(|hit| hit.fraction == 0.0) {
                    return best;
                }
            }
        }
        for scene_body in &self.bodies {
            let body = &scene_body.body;
            let candidate = if body.angle == 0.0 {
                sweep_candidate(query, body.center, body.half_extents)
            } else {
                sweep_candidate_oriented(query, body.center, body.half_extents, body.angle)
            };
            if let Some((fraction, normal, point)) = candidate {
                consider_sweep_hit(
                    &mut best,
                    Cast2dHit {
                        target: Ray2dTarget::Body(scene_body.owner),
                        owner: Some(scene_body.owner),
                        fraction,
                        normal,
                        point,
                    },
                );
                if best.is_some_and(|hit| hit.fraction == 0.0) {
                    return best;
                }
            }
        }
        best
    }
}

fn push_overlap_2d(
    hits: &mut Vec<Overlap2dHit>,
    max_results: usize,
    target: Ray2dTarget,
    owner: Option<NodeId>,
    overlaps: bool,
) {
    if !overlaps || hits.len() >= max_results {
        return;
    }
    let hit = Overlap2dHit { target, owner };
    if !hits.contains(&hit) {
        hits.push(hit);
    }
}

fn closest_point_on_aabb_2d(point: [f64; 2], center: [f64; 2], half: [f64; 2]) -> [f64; 2] {
    [
        point[0].clamp(center[0] - half[0], center[0] + half[0]),
        point[1].clamp(center[1] - half[1], center[1] + half[1]),
    ]
}

fn normalize_2d(vector: [f64; 2]) -> Option<[f64; 2]> {
    let length = libm::hypot(vector[0], vector[1]);
    (length.is_finite() && length > 0.0).then(|| [vector[0] / length, vector[1] / length])
}

/// Outward contact normal for a box sweep at `impact_center`.
///
/// `tolerance` is the border band: gaps within `-tolerance` of the Minkowski
/// boundary still classify as face/corner contact. Face contacts return the
/// outward face axis, corner contacts return the radial direction from the
/// target corner to the moving centre, and interior overlaps return the
/// minimum-penetration axis with ties preferring `+x`.
fn box_contact_normal(
    impact_center: [f64; 2],
    target_center: [f64; 2],
    target_half: [f64; 2],
    moving_half: [f64; 2],
    tolerance: f64,
) -> [f64; 2] {
    let delta = [
        impact_center[0] - target_center[0],
        impact_center[1] - target_center[1],
    ];
    let core_half = [
        moving_half[0] + target_half[0],
        moving_half[1] + target_half[1],
    ];
    let gaps = [delta[0].abs() - core_half[0], delta[1].abs() - core_half[1]];
    let signs = [
        if delta[0] >= 0.0 { 1.0 } else { -1.0 },
        if delta[1] >= 0.0 { 1.0 } else { -1.0 },
    ];
    let band = -tolerance;
    if gaps[0] >= band && gaps[1] >= band {
        let corner = [
            target_center[0] + signs[0] * target_half[0],
            target_center[1] + signs[1] * target_half[1],
        ];
        let radial = [impact_center[0] - corner[0], impact_center[1] - corner[1]];
        if let Some(normal) = normalize_2d(radial) {
            return normal;
        }
        let fallback = [signs[0] * moving_half[0], signs[1] * moving_half[1]];
        if let Some(normal) = normalize_2d(fallback) {
            return normal;
        }
        return [signs[0], 0.0];
    }
    if gaps[0] >= band {
        return [signs[0], 0.0];
    }
    if gaps[1] >= band {
        return [0.0, signs[1]];
    }
    if gaps[0] >= gaps[1] {
        [signs[0], 0.0]
    } else {
        [0.0, signs[1]]
    }
}

/// Outward contact normal for a circle sweep at `impact_center`.
fn circle_contact_normal(
    impact_center: [f64; 2],
    target_center: [f64; 2],
    target_half: [f64; 2],
) -> [f64; 2] {
    let closest = closest_point_on_aabb_2d(impact_center, target_center, target_half);
    let radial = [impact_center[0] - closest[0], impact_center[1] - closest[1]];
    if let Some(normal) = normalize_2d(radial) {
        return normal;
    }
    let delta = [
        impact_center[0] - target_center[0],
        impact_center[1] - target_center[1],
    ];
    let faces = [
        target_half[0] - delta[0].abs(),
        target_half[1] - delta[1].abs(),
    ];
    let axis = usize::from(faces[1] < faces[0]);
    let sign = if delta[axis] >= 0.0 { 1.0 } else { -1.0 };
    if axis == 0 { [sign, 0.0] } else { [0.0, sign] }
}

/// Returns the earliest entry distance for a unit ray against a rounded
/// rectangle (a 2D AABB core inflated by `radius`). The third dimension only
/// provides the core/tolerance structure of the shared rounded-box helper.
fn raycast_rounded_box_2d(
    origin: [f64; 2],
    direction: [f64; 2],
    center: [f64; 2],
    half: [f64; 2],
    radius: f64,
    max_distance: f64,
) -> Option<f64> {
    let (time, _) = physics::linear_3d::raycast_rounded_box(
        [origin[0], origin[1], 0.0],
        [direction[0], direction[1], 0.0],
        [center[0], center[1], 0.0],
        [half[0], half[1], 1.0],
        radius,
        max_distance,
    )?;
    (time.is_finite() && time >= 0.0).then_some(time)
}

/// Enclosing AABB scale of an oriented target box; for zero angle this is
/// exactly [`box_scale`].
fn oriented_box_scale(center: [f64; 2], half_extents: [f64; 2], angle: f64) -> f64 {
    let (ux, uy) = rotation_axes(angle);
    let extent_x = half_extents[0] * ux[0].abs() + half_extents[1] * uy[0].abs();
    let extent_y = half_extents[0] * ux[1].abs() + half_extents[1] * uy[1].abs();
    box_scale(center, [extent_x, extent_y])
}

/// Sweep against an oriented target; shares the AABB tolerance semantics and
/// returns the SAT face normal and closest target point at impact.
fn sweep_candidate_oriented(
    shape: SweepShape,
    target_center: [f64; 2],
    target_half: [f64; 2],
    target_angle: f64,
) -> Option<(f64, [f64; 2], [f64; 2])> {
    let tolerance = pair_tolerance(
        shape.scale(),
        oriented_box_scale(target_center, target_half, target_angle),
    );
    match shape {
        SweepShape::Box {
            center,
            half_extents,
            displacement,
        } => sweep_box_against_obb(
            center,
            half_extents,
            displacement,
            target_center,
            target_half,
            target_angle,
            tolerance,
        ),
        SweepShape::Circle {
            center,
            radius,
            displacement,
        } => sweep_circle_against_obb(
            center,
            radius,
            displacement,
            target_center,
            target_half,
            target_angle,
            tolerance,
        ),
    }
}

fn sweep_candidate(
    shape: SweepShape,
    target_center: [f64; 2],
    target_half: [f64; 2],
) -> Option<(f64, [f64; 2], [f64; 2])> {
    let center = shape.center();
    let displacement = shape.displacement();
    let core_half = shape.core_half(target_half);
    let tolerance = pair_tolerance(shape.scale(), box_scale(target_center, target_half));
    let tolerance_radius = shape.tolerance_radius(tolerance);
    if circle_aabb_distance_2d(center, target_center, core_half) <= tolerance_radius {
        let normal = shape.contact_normal(center, target_center, target_half, tolerance);
        let point = closest_point_on_aabb_2d(center, target_center, target_half);
        return Some((0.0, normal, point));
    }
    let length = libm::hypot(displacement[0], displacement[1]);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let direction = [displacement[0] / length, displacement[1] / length];
    let cast = |radius: f64| {
        raycast_rounded_box_2d(center, direction, target_center, core_half, radius, length)
    };
    let time = cast(shape.exact_radius()).or_else(|| cast(tolerance_radius))?;
    let fraction = (time / length).clamp(0.0, 1.0);
    let impact = [
        center[0] + displacement[0] * fraction,
        center[1] + displacement[1] * fraction,
    ];
    let normal = shape.contact_normal(impact, target_center, target_half, tolerance);
    let point = closest_point_on_aabb_2d(impact, target_center, target_half);
    Some((fraction, normal, point))
}

fn consider_sweep_hit(best: &mut Option<Cast2dHit>, candidate: Cast2dHit) {
    let replace = match best {
        None => true,
        Some(current) => {
            if candidate.fraction == 0.0 {
                current.fraction > 0.0
            } else if current.fraction == 0.0 {
                false
            } else {
                candidate.fraction + FRACTION_TIE_TOLERANCE < current.fraction
            }
        }
    };
    if replace {
        *best = Some(candidate);
    }
}

fn ray_aabb_2d(
    origin: [f64; 2],
    direction: [f64; 2],
    center: [f64; 2],
    half: [f64; 2],
) -> Option<(f64, [f64; 2])> {
    let xyz = |p: [f64; 2]| [p[0], p[1], 0.];
    let (time, [x, y, _]) = physics::linear_3d::raycast_rounded_box(
        xyz(origin),
        xyz(direction),
        xyz(center),
        [half[0], half[1], 1.],
        0.,
        f64::MAX,
    )?;
    Some((time, [x, y]))
}

/// Finite magnitude helper: non-finite or overflowing scales saturate to
/// `f64::MAX` instead of propagating `inf` or `NaN`.
fn finite_scale(scale: f64) -> f64 {
    if scale.is_finite() {
        scale.max(0.0)
    } else {
        f64::MAX
    }
}

/// Finite relative border tolerance for two shape magnitudes. Because the
/// saturated pair scale is at most `f64::MAX`, `64 * f64::EPSILON * scale`
/// stays finite (at most about `2.55e294`) and comparisons can never widen to
/// infinity.
fn pair_tolerance(first: f64, second: f64) -> f64 {
    let scale = finite_scale(first).max(finite_scale(second));
    let tolerance = OVERLAP_TOLERANCE * scale;
    if tolerance.is_finite() {
        tolerance
    } else {
        f64::MAX
    }
}

fn box_scale(center: [f64; 2], half_extents: [f64; 2]) -> f64 {
    (0..2).fold(0.0_f64, |scale, axis| {
        scale.max(finite_scale(center[axis].abs() + half_extents[axis]))
    })
}

fn circle_scale(center: [f64; 2], radius: f64) -> f64 {
    let radius = finite_scale(radius);
    center.iter().fold(radius, |scale, value| {
        scale.max(finite_scale(value.abs() + radius))
    })
}

/// Exact Euclidean distance between two closed 2D axis-aligned boxes.
fn aabb_aabb_distance_2d(
    first_center: [f64; 2],
    first_half: [f64; 2],
    second_center: [f64; 2],
    second_half: [f64; 2],
) -> f64 {
    let mut squared = 0.0;
    for axis in 0..2 {
        let gap =
            (first_center[axis] - second_center[axis]).abs() - first_half[axis] - second_half[axis];
        if gap.is_nan() {
            return f64::INFINITY;
        }
        if gap > 0.0 {
            squared += gap * gap;
        }
    }
    squared.sqrt()
}

fn circle_aabb_distance_2d(center: [f64; 2], box_center: [f64; 2], half: [f64; 2]) -> f64 {
    if !center
        .iter()
        .chain(box_center.iter())
        .chain(half.iter())
        .all(|value| value.is_finite())
    {
        return f64::INFINITY;
    }
    let mut squared = 0.0;
    for axis in 0..2 {
        let min = box_center[axis] - half[axis];
        let max = box_center[axis] + half[axis];
        let delta = if center[axis] < min {
            min - center[axis]
        } else if center[axis] > max {
            center[axis] - max
        } else {
            0.0
        };
        squared += delta * delta;
    }
    squared.sqrt()
}

#[allow(clippy::too_many_arguments)]
fn consider_2d(
    best: &mut Option<Raycast2dHit>,
    target: Ray2dTarget,
    owner: Option<NodeId>,
    distance: f64,
    normal: [f64; 2],
    origin: [f64; 2],
    direction: [f64; 2],
    max_distance: f64,
) {
    if distance <= 0.0 || distance > max_distance {
        return;
    }
    let mut normal = normal;
    if normal[0] * direction[0] + normal[1] * direction[1] > 0.0 {
        normal = [-normal[0], -normal[1]];
    }
    if best.is_none_or(|hit| distance < hit.distance) {
        *best = Some(Raycast2dHit {
            target,
            owner,
            distance,
            normal,
            point: [
                origin[0] + direction[0] * distance,
                origin[1] + direction[1] * distance,
            ],
        });
    }
}

#[cfg(test)]
mod query_tests;

#[cfg(test)]
mod overlap_box_tests;

#[cfg(test)]
mod sweep_tests;
