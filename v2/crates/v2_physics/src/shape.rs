use crate::{BoxCollider, SphereCollider};
use v2_ecs::{Entity, TransformComponent, World};
use v2_math::{Aabb, DVec3, Quat, Ray, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Box(Vec3),
    Sphere(f32),
}

impl Shape {
    /// Scaled shape of an entity and whether it is static. A box wins over a sphere.
    pub fn of(world: &World, entity: Entity, scale: Vec3) -> Option<(Self, bool)> {
        if let Some(c) = world.get::<BoxCollider>(entity) {
            return Some((Self::Box(c.half_extents * scale), c.is_static));
        }
        let c = world.get::<SphereCollider>(entity)?;
        let radius = c.radius * scale.x.max(scale.y).max(scale.z);
        Some((Self::Sphere(radius), c.is_static))
    }

    /// Radius of the largest ball that fits inside.
    pub(crate) fn inner_radius(self) -> f32 {
        match self {
            Self::Box(h) => h.x.min(h.y).min(h.z),
            Self::Sphere(r) => r,
        }
    }

    pub(crate) fn outer_radius(self) -> f32 {
        match self {
            Self::Box(h) => h.length(),
            Self::Sphere(r) => r,
        }
    }

    /// Half size of the axis-aligned box around the rotated shape.
    pub fn extents(self, axes: &[Vec3; 3]) -> Vec3 {
        match self {
            Self::Box(h) => axes[0].abs() * h.x + axes[1].abs() * h.y + axes[2].abs() * h.z,
            Self::Sphere(r) => Vec3::splat(r),
        }
    }

    /// Principal inverse inertia of a solid shape.
    pub(crate) fn inverse_inertia(self, mass: f32) -> Vec3 {
        match self {
            Self::Box(h) => {
                let (x, y, z) = (h.x * h.x, h.y * h.y, h.z * h.z);
                Vec3::new(
                    3.0 / (mass * (y + z)),
                    3.0 / (mass * (x + z)),
                    3.0 / (mass * (x + y)),
                )
            }
            Self::Sphere(r) => Vec3::splat(2.5 / (mass * r * r)),
        }
    }

    pub fn raycast(self, center: DVec3, rotation: Quat, ray: Ray, max_dist: f32) -> Option<f32> {
        let origin = (ray.origin - center).as_vec3();
        match self {
            Self::Box(h) => {
                let inv = rotation.conjugate();
                let local = Ray {
                    origin: inv.rotate_vec3(origin).as_dvec3(),
                    dir: inv.rotate_vec3(ray.dir),
                };
                Aabb::from_center_half(Vec3::ZERO, h).intersect_ray(local, max_dist)
            }
            Self::Sphere(r) => {
                let along = -origin.dot(ray.dir);
                let miss_sq = (origin + ray.dir * along).length_sq();
                if miss_sq > r * r {
                    return None;
                }
                let half_chord = (r * r - miss_sq).sqrt();
                let t = (along - half_chord).max(0.0);
                (along + half_chord >= 0.0 && t <= max_dist).then_some(t)
            }
        }
    }
}

/// Axis-aligned world bounds of an entity's collider, for tools and coarse queries.
pub fn collider_bounds(world: &World, entity: Entity) -> Option<Aabb> {
    let tr = world.get::<TransformComponent>(entity)?;
    let (shape, _) = Shape::of(world, entity, tr.scale)?;
    let half = shape.extents(&axes_of(tr.rotation));
    Some(Aabb::from_center_half(tr.position.as_vec3(), half))
}

pub(crate) fn axes_of(q: Quat) -> [Vec3; 3] {
    [Vec3::X, Vec3::Y, Vec3::Z].map(|a| q.rotate_vec3(a))
}
