//! Queries against oriented composites: ray casts, closest points and
//! distances. Shape overlap and SAT-gap helpers live in the contacts module.
use super::body::{OrientedCompositeBody3D, StaticOrientedComposite3D};
use super::part::CompositeWorldShape;
use crate::math::{add, finite3, norm, scale, sub};
use crate::oriented_3d::{Obb3, quat_rotate, ray_obb_3d_obb};
use crate::oriented_capsule_3d::ray_capsule;

/// Nearest ray hit on a composite.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeRayHit {
    /// Distance along the normalized ray direction.
    pub distance: f64,
    /// World-space hit point.
    pub point: [f64; 3],
    /// Outward unit normal at the hit.
    pub normal: [f64; 3],
    /// First part hit (lowest index on an exact distance tie).
    pub part_index: usize,
}

fn ray_sphere(
    origin: [f64; 3],
    direction: [f64; 3],
    center: [f64; 3],
    radius: f64,
) -> Option<(f64, [f64; 3])> {
    let offset = sub(origin, center);
    let half_b = crate::math::dot(offset, direction);
    let c = crate::math::dot(offset, offset) - radius * radius;
    let discriminant = half_b * half_b - c;
    if discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let enter = -half_b - root;
    let exit = -half_b + root;
    let distance = if enter > 0.0 {
        enter
    } else if exit >= 0.0 {
        exit
    } else {
        return None;
    };
    if !distance.is_finite() {
        return None;
    }
    let point = add(origin, scale(direction, distance));
    let normal = scale(sub(point, center), radius.recip());
    Some((distance, normal))
}

fn ray_world_shape(
    shape: CompositeWorldShape,
    origin: [f64; 3],
    direction: [f64; 3],
) -> Option<(f64, [f64; 3])> {
    match shape {
        CompositeWorldShape::Box(Obb3 {
            center,
            half_extents,
            rotation,
        }) => {
            let obb = Obb3::new(center, half_extents, rotation);
            ray_obb_3d_obb(origin, direction, obb)
        }
        CompositeWorldShape::Capsule(capsule) => {
            // `ray_capsule` normalizes its direction internally.
            ray_capsule(origin, direction, capsule)
        }
        CompositeWorldShape::Sphere { center, radius } => {
            ray_sphere(origin, direction, center, radius)
        }
    }
}

fn validate_ray(origin: [f64; 3], direction: [f64; 3], max_distance: f64) -> Option<[f64; 3]> {
    if !finite3(origin) || !finite3(direction) || !max_distance.is_finite() || max_distance < 0.0 {
        return None;
    }
    let length = norm(direction);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    Some(scale(direction, length.recip()))
}

fn ray_against_parts(
    parts: impl Iterator<Item = CompositeWorldShape>,
    origin: [f64; 3],
    direction: [f64; 3],
    max_distance: f64,
) -> Option<CompositeRayHit> {
    let direction = validate_ray(origin, direction, max_distance)?;
    let mut best: Option<CompositeRayHit> = None;
    for (part_index, shape) in parts.enumerate() {
        let Some((distance, normal)) = ray_world_shape(shape, origin, direction) else {
            continue;
        };
        if !distance.is_finite() || distance < 0.0 || distance > max_distance {
            continue;
        }
        let better = best.as_ref().is_none_or(|current| {
            distance.total_cmp(&current.distance) == std::cmp::Ordering::Less
        });
        if better {
            let point = add(origin, scale(direction, distance));
            best = Some(CompositeRayHit {
                distance,
                point,
                normal,
                part_index,
            });
        }
    }
    best
}

/// Casts a ray against a dynamic composite.
///
/// `direction` is normalized internally and may have any non-zero length.
/// Returns the nearest part hit within `max_distance`; ties prefer the lower
/// part index. A ray starting inside a part reports that part's exit. Invalid
/// input returns `None`.
#[must_use]
pub fn ray_oriented_composite_3d(
    body: &OrientedCompositeBody3D,
    origin: [f64; 3],
    direction: [f64; 3],
    max_distance: f64,
) -> Option<CompositeRayHit> {
    if !body.valid() {
        return None;
    }
    ray_against_parts(
        body.world_parts().into_iter(),
        origin,
        direction,
        max_distance,
    )
}

/// Casts a ray against a static composite; semantics match
/// [`ray_oriented_composite_3d`].
#[must_use]
pub fn ray_static_oriented_composite_3d(
    fixed: &StaticOrientedComposite3D,
    origin: [f64; 3],
    direction: [f64; 3],
    max_distance: f64,
) -> Option<CompositeRayHit> {
    if !fixed.valid() {
        return None;
    }
    ray_against_parts(
        fixed.world_parts().into_iter(),
        origin,
        direction,
        max_distance,
    )
}

fn closest_point_against_parts(
    parts: impl Iterator<Item = CompositeWorldShape>,
    point: [f64; 3],
) -> [f64; 3] {
    if !finite3(point) {
        return [f64::NAN; 3];
    }
    let mut best: Option<(f64, [f64; 3])> = None;
    for shape in parts {
        let distance = shape.distance(point);
        if !distance.is_finite() {
            continue;
        }
        let closer = best.is_none_or(|(current, _)| distance < current);
        if closer {
            best = Some((distance, shape.closest_point(point)));
        }
    }
    best.map_or([f64::NAN; 3], |(_, closest)| closest)
}

fn distance_against_parts(
    parts: impl Iterator<Item = CompositeWorldShape>,
    point: [f64; 3],
) -> f64 {
    if !finite3(point) {
        return f64::NAN;
    }
    let mut best = f64::INFINITY;
    for shape in parts {
        let distance = shape.distance(point);
        if distance.is_finite() {
            best = best.min(distance);
        }
    }
    if best == f64::INFINITY {
        f64::NAN
    } else {
        best
    }
}

/// Closest point on a composite to a world point.
///
/// The part with the smallest solid distance wins (ties prefer the lower
/// part index); the returned point follows
/// [`CompositeWorldShape::closest_point`] (a point inside a box clamps to
/// itself, while capsule and sphere points project to the boundary).
#[must_use]
pub fn closest_point_on_composite(body: &OrientedCompositeBody3D, point: [f64; 3]) -> [f64; 3] {
    closest_point_against_parts(body.world_parts().into_iter(), point)
}

/// Closest point on a static composite to a world point.
#[must_use]
pub fn closest_point_on_static_oriented_composite(
    fixed: &StaticOrientedComposite3D,
    point: [f64; 3],
) -> [f64; 3] {
    closest_point_against_parts(fixed.world_parts().into_iter(), point)
}

/// Euclidean distance from a world point to a composite (zero inside).
#[must_use]
pub fn distance_point_composite(body: &OrientedCompositeBody3D, point: [f64; 3]) -> f64 {
    distance_against_parts(body.world_parts().into_iter(), point)
}

/// Euclidean distance from a world point to a static composite (zero inside).
#[must_use]
pub fn distance_point_static_oriented_composite(
    fixed: &StaticOrientedComposite3D,
    point: [f64; 3],
) -> f64 {
    distance_against_parts(fixed.world_parts().into_iter(), point)
}

/// Convenience: world-space transform of a composite-local point.
#[must_use]
pub fn composite_local_to_world(body: &OrientedCompositeBody3D, local: [f64; 3]) -> [f64; 3] {
    add(body.center, quat_rotate(body.orientation, local))
}
