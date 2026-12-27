use crate::mesh::{TriMesh, over};
use crate::narrow::{Posed, UNIT, collide};
use crate::{BoxCollider, CapsuleCollider, CollisionMesh, MeshCollider, SphereCollider, Trigger};
use std::f32::consts::PI;
use std::sync::Arc;
use v2_ecs::{Entity, Inactive, Pack, Packer, TransformComponent, Unpacker, World};
use v2_math::{Aabb, DVec3, Quat, Ray, Vec3};

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Box(Vec3),
    Sphere(f32),
    /// Everything within `radius` of a line of length `2 * half` along the local Y axis.
    Capsule {
        half: f32,
        radius: f32,
    },
    /// A surface without an inside, which never moves.
    Mesh {
        mesh: Arc<TriMesh>,
        scale: Vec3,
        two_sided: bool,
    },
}

/// A mesh comes back without its triangles, which the world still has.
impl Pack for Shape {
    fn pack(&self, to: &mut Packer) {
        match self {
            Self::Box(half) => (0u8, *half).pack(to),
            Self::Sphere(radius) => (1u8, *radius).pack(to),
            Self::Capsule { half, radius } => (2u8, *half, *radius).pack(to),
            Self::Mesh {
                mesh: _,
                scale,
                two_sided,
            } => (3u8, *scale, *two_sided).pack(to),
        }
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        Some(match u8::unpack(from)? {
            0 => Self::Box(from.read()?),
            1 => Self::Sphere(from.read()?),
            2 => Self::Capsule {
                half: from.read()?,
                radius: from.read()?,
            },
            3 => Self::Mesh {
                mesh: Arc::default(),
                scale: from.read()?,
                two_sided: from.read()?,
            },
            _ => return None,
        })
    }
}

impl Shape {
    /// Scaled shape of an entity and whether it is static. Of several colliders the first one in
    /// the order box, sphere, capsule, mesh counts.
    pub fn of(world: &World, entity: Entity, scale: Vec3) -> Option<(Self, bool)> {
        // A mirrored object has the same size.
        let size = scale.abs();
        if let Some(c) = world.get::<BoxCollider>(entity) {
            return Some((Self::Box(c.half_extents * size), c.is_static));
        }
        if let Some(c) = world.get::<SphereCollider>(entity) {
            let radius = c.radius * size.x.max(size.y).max(size.z);
            return Some((Self::Sphere(radius), c.is_static));
        }
        if let Some(c) = world.get::<CapsuleCollider>(entity) {
            let radius = c.radius * size.x.max(size.z);
            let half = (0.5 * c.height * size.y - radius).max(0.0);
            return Some((Self::Capsule { half, radius }, c.is_static));
        }
        let two_sided = world.get::<MeshCollider>(entity)?.two_sided;
        let mesh = world.get::<CollisionMesh>(entity)?.0.clone();
        let mesh = Self::Mesh {
            mesh,
            scale,
            two_sided,
        };
        Some((mesh, true))
    }

    /// The same for things that can be touched, which zones, shapes without a size and what is
    /// switched off cannot.
    pub(crate) fn solid(world: &World, entity: Entity, scale: Vec3) -> Option<(Self, bool)> {
        if world.has::<Trigger>(entity) || world.has::<Inactive>(entity) {
            return None;
        }
        Self::of(world, entity, scale).filter(|(shape, _)| {
            shape.is_mesh() || shape.inner_radius() > 0.0 && shape.outer_radius().is_finite()
        })
    }

    pub(crate) fn is_mesh(&self) -> bool {
        matches!(self, Self::Mesh { .. })
    }

    /// Middle of the shape in the scaled space of its object. Everything else is relative to it.
    pub(crate) fn center(&self) -> Vec3 {
        match self {
            Self::Mesh { mesh, scale, .. } => mesh.center * *scale,
            _ => Vec3::ZERO,
        }
    }

    /// Radius of the largest ball that fits inside.
    pub(crate) fn inner_radius(&self) -> f32 {
        match *self {
            Self::Box(h) => h.x.min(h.y).min(h.z),
            Self::Sphere(r) | Self::Capsule { radius: r, .. } => r,
            Self::Mesh { .. } => 0.0,
        }
    }

    /// Distance of a round surface from the point or line inside it.
    pub(crate) fn round(&self) -> Option<f32> {
        match *self {
            Self::Sphere(r) | Self::Capsule { radius: r, .. } => Some(r),
            _ => None,
        }
    }

    pub(crate) fn outer_radius(&self) -> f32 {
        match *self {
            Self::Box(h) => h.length(),
            Self::Sphere(r) => r,
            Self::Capsule { half, radius } => half + radius,
            Self::Mesh {
                ref mesh, scale, ..
            } => (mesh.half * scale).length(),
        }
    }

    pub(crate) fn volume(&self) -> f32 {
        match *self {
            Self::Box(h) => 8.0 * h.x * h.y * h.z,
            Self::Sphere(r) => 4.0 / 3.0 * PI * r * r * r,
            Self::Capsule { half, radius: r } => PI * r * r * (2.0 * half + 4.0 / 3.0 * r),
            Self::Mesh { .. } => 0.0,
        }
    }

    /// Half size of the axis-aligned box around the rotated shape.
    pub fn extents(&self, axes: &[Vec3; 3]) -> Vec3 {
        let boxed = |h: Vec3| axes[0].abs() * h.x + axes[1].abs() * h.y + axes[2].abs() * h.z;
        match *self {
            Self::Box(h) => boxed(h),
            Self::Sphere(r) => Vec3::splat(r),
            Self::Capsule { half, radius } => axes[1].abs() * half + Vec3::splat(radius),
            Self::Mesh {
                ref mesh, scale, ..
            } => boxed(mesh.half * scale.abs()),
        }
    }

    /// Principal inverse inertia of a solid shape.
    pub(crate) fn inverse_inertia(&self, mass: f32) -> Vec3 {
        match *self {
            Self::Box(h) => {
                let (x, y, z) = (h.x * h.x, h.y * h.y, h.z * h.z);
                Vec3::new(
                    3.0 / (mass * (y + z)),
                    3.0 / (mass * (x + z)),
                    3.0 / (mass * (x + y)),
                )
            }
            Self::Sphere(r) => Vec3::splat(2.5 / (mass * r * r)),
            Self::Capsule { half, radius: r } => {
                // The straight part and both caps, which together make a ball.
                let (tube, ball) = (2.0 * half, 4.0 / 3.0 * r);
                let (tube, ball) = (mass * tube / (tube + ball), mass * ball / (tube + ball));
                let along = r * r * (0.5 * tube + 0.4 * ball);
                let across = tube * (0.25 * r * r + half * half / 3.0)
                    + ball * (0.4 * r * r + half * half + 0.75 * half * r);
                Vec3::new(1.0 / across, 1.0 / along, 1.0 / across)
            }
            Self::Mesh { .. } => Vec3::ZERO,
        }
    }

    /// Distance to the surface and its normal. A ray that starts inside is at the surface already.
    pub fn raycast(
        &self,
        center: DVec3,
        rotation: Quat,
        ray: Ray,
        max_dist: f32,
    ) -> Option<(f32, Vec3)> {
        let origin = (ray.origin - center).as_vec3();
        if let Self::Mesh {
            mesh,
            scale,
            two_sided,
        } = self
        {
            let inv = rotation.conjugate();
            let local = |v: Vec3| over(inv.rotate_vec3(v), *scale);
            let hit = mesh.raycast(local(origin), local(ray.dir), max_dist, *two_sided);
            return hit.map(|(t, n)| {
                let n = rotation.rotate_vec3(over(n, *scale));
                (t, n.normalize_or_zero())
            });
        }
        let t = self.enter(origin, rotation, ray.dir, max_dist)?;
        let n = surface_normal(self, &axes_of(rotation), origin + ray.dir * t);
        Some((t, n))
    }

    /// Where a ray meets a shape with an inside.
    fn enter(&self, origin: Vec3, rotation: Quat, dir: Vec3, max_dist: f32) -> Option<f32> {
        // Where a ray enters and leaves a circle or ball around the origin. `a` is the squared
        // length of `dir`.
        let round = |origin: Vec3, dir: Vec3, a: f32, r: f32| {
            let along = -origin.dot(dir) / a;
            let miss_sq = (origin + dir * along).length_sq();
            let half_chord = ((r * r - miss_sq) / a).sqrt();
            let t = (along - half_chord).max(0.0);
            // Without a hit these are not numbers.
            (along + half_chord >= 0.0 && t <= max_dist).then_some(t)
        };
        match *self {
            Self::Box(h) => {
                let inv = rotation.conjugate();
                let local = Ray {
                    origin: inv.rotate_vec3(origin).as_dvec3(),
                    dir: inv.rotate_vec3(dir),
                };
                Aabb::from_center_half(Vec3::ZERO, h).intersect_ray(local, max_dist)
            }
            Self::Sphere(r) => round(origin, dir, 1.0, r),
            Self::Capsule { half, radius } => {
                let axis = rotation.rotate_vec3(Vec3::Y);
                let (start, speed) = (origin.dot(axis), dir.dot(axis));
                let (o, d) = (origin - axis * start, dir - axis * speed);
                if o.length() <= radius && start.abs() <= half {
                    return Some(0.0);
                }
                let side = round(o, d, d.length_sq(), radius)
                    .filter(|t| (start + speed * t).abs() <= half);
                let caps = [half, -half].map(|y| round(origin - axis * y, dir, 1.0, radius));
                let hits = caps.into_iter().chain([side]).flatten();
                hits.min_by(f32::total_cmp)
            }
            Self::Mesh { .. } => None,
        }
    }
}

/// Every object with a collider that is not a zone, once: pose, shape and whether it is static.
pub(crate) fn colliders(
    world: &World,
) -> impl Iterator<Item = (Entity, &TransformComponent, Shape, bool)> {
    let boxed = |e: &Entity| world.has::<BoxCollider>(*e);
    let boxes = world.iter::<BoxCollider>().map(|(e, _)| e);
    let spheres = world.iter::<SphereCollider>().map(|(e, _)| e);
    let capsules = world.iter::<CapsuleCollider>().map(|(e, _)| e);
    let meshes = world.iter::<MeshCollider>().map(|(e, _)| e);
    let meshes = meshes.filter(|&e| !world.has::<CapsuleCollider>(e));
    let others = capsules.chain(meshes);
    let others = others.filter(|&e| !world.has::<SphereCollider>(e));
    let all = boxes.chain(spheres.chain(others).filter(move |e| !boxed(e)));
    all.filter_map(|e| {
        let tr = world.get::<TransformComponent>(e)?;
        let (shape, is_static) = Shape::solid(world, e, tr.scale)?;
        Some((e, tr, shape, is_static))
    })
}

/// Outward direction of the surface nearest to `offset` from the centre of a shape.
fn surface_normal(shape: &Shape, axes: &[Vec3; 3], offset: Vec3) -> Vec3 {
    let half = match *shape {
        Shape::Box(half) => half.to_array(),
        Shape::Sphere(_) | Shape::Mesh { .. } => return offset.normalize_or_zero(),
        Shape::Capsule { half, .. } => {
            let along = axes[1].dot(offset).clamp(-half, half);
            return (offset - axes[1] * along).normalize_or_zero();
        }
    };
    let depth = |i: usize| axes[i].dot(offset).abs() - half[i];
    let i = (1..3).fold(0, |b, i| if depth(i) > depth(b) { i } else { b });
    axes[i] * axes[i].dot(offset).signum()
}

/// Axis-aligned world bounds of an entity's collider, for tools and coarse queries.
pub fn collider_bounds(world: &World, entity: Entity) -> Option<Aabb> {
    let tr = world.get::<TransformComponent>(entity)?;
    let (shape, _) = Shape::of(world, entity, tr.scale)?;
    let half = shape.extents(&axes_of(tr.rotation));
    Some(Aabb::from_center_half(middle(tr, &shape).as_vec3(), half))
}

/// Middle, rotation and half size of the box around a collider that turns with it.
pub fn collider_box(world: &World, entity: Entity) -> Option<(DVec3, Quat, Vec3)> {
    let tr = world.get::<TransformComponent>(entity)?;
    let (shape, _) = Shape::of(world, entity, tr.scale)?;
    let half = shape.extents(&UNIT);
    Some((middle(tr, &shape), tr.rotation, half))
}

/// Whether a collider reaches into a box with its sides along the axes. A mesh does with its
/// surface only.
pub fn overlaps(world: &World, entity: Entity, center: DVec3, half: Vec3) -> bool {
    let Some(tr) = world.get::<TransformComponent>(entity) else {
        return false;
    };
    let Some((shape, _)) = Shape::of(world, entity, tr.scale) else {
        return false;
    };
    let axes = &axes_of(tr.rotation);
    let d = (center - middle(tr, &shape)).as_vec3();
    let apart = d.abs() - half - shape.extents(axes);
    if apart.x.max(apart.y).max(apart.z) >= 0.0 {
        return false;
    }
    if let Shape::Mesh { mesh, scale, .. } = &shape {
        return mesh.meets((*scale, axes), d, half);
    }
    let (shape, solid) = (&shape, &Shape::Box(half));
    let unturned = Posed {
        shape: solid,
        axes: &UNIT,
    };
    collide(Posed { shape, axes }, unturned, d, 0.0).is_some()
}

/// World position of the centre of an object's shape.
pub(crate) fn middle(tr: &TransformComponent, shape: &Shape) -> DVec3 {
    tr.position + tr.rotation.rotate_vec3(shape.center()).as_dvec3()
}

/// Axis along which positions differ the most.
pub(crate) fn widest_axis(positions: impl Iterator<Item = DVec3>) -> usize {
    let (mut sum, mut sum_sq, mut n) = ([0.0; 3], [0.0; 3], 0.0);
    for p in positions {
        n += 1.0;
        for (i, x) in p.to_array().into_iter().enumerate() {
            sum[i] += x;
            sum_sq[i] += x * x;
        }
    }
    let spread = |i: usize| sum_sq[i] - sum[i] * sum[i] / n;
    (1..3).fold(0, |b, i| if spread(i) > spread(b) { i } else { b })
}

pub(crate) fn axes_of(q: Quat) -> [Vec3; 3] {
    UNIT.map(|a| q.rotate_vec3(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_of_a_flat_box_points_out_of_its_nearest_face() {
        let turn = Quat::from_axis_angle(Vec3::Z, 0.5);
        let axes = axes_of(turn);
        let slab = Shape::Box(Vec3::new(3.0, 0.1, 3.0));
        for (at, normal) in [
            (Vec3::new(2.0, 0.1, 1.0), Vec3::Y),
            (Vec3::new(2.0, -0.1, 1.0), -Vec3::Y),
            (Vec3::new(-3.0, 0.05, 1.0), -Vec3::X),
        ] {
            let got = surface_normal(&slab, &axes, turn.rotate_vec3(at));
            assert!((got - turn.rotate_vec3(normal)).length() < 1e-4, "{got:?}");
        }
    }

    #[test]
    fn mass_of_a_capsule_matches_a_sum_over_small_cubes() {
        let (half, radius, step) = (0.7, 0.4, 0.02);
        let shape = Shape::Capsule { half, radius };
        let (mut volume, mut moments) = (0.0, Vec3::ZERO);
        let n = ((half + radius) / step) as i32;
        for i in 0..(2 * n).pow(3) {
            let cell = [i % (2 * n), i / (2 * n) % (2 * n), i / (2 * n) / (2 * n)];
            let [x, y, z] = cell.map(|c| ((c - n) as f32 + 0.5) * step);
            let beyond = (y.abs() - half).max(0.0);
            if x * x + z * z + beyond * beyond <= radius * radius {
                volume += 1.0;
                moments += Vec3::new(y * y + z * z, x * x + z * z, x * x + y * y);
            }
        }
        let ratio = shape.volume() / (volume * step.powi(3));
        assert!((ratio - 1.0).abs() < 0.005, "{ratio}");
        let ratio = shape.inverse_inertia(3.0) * moments * (3.0 / volume);
        assert!((ratio - Vec3::ONE).length() < 0.01, "{ratio:?}");
    }

    #[test]
    fn ray_tells_the_normal_of_a_stretched_mesh() {
        let points = [[0.0, 0.0, 0.0], [0.0, 1.0, 2.0], [2.0, 1.0, 0.0]];
        let mesh = Arc::new(TriMesh::new(&points, &[0, 1, 2]).unwrap());
        let turn = Quat::from_axis_angle(Vec3::new(1.0, 2.0, 0.5).normalize(), 0.9);
        for scale in [
            Vec3::ONE,
            Vec3::new(3.0, 0.5, 1.0),
            Vec3::new(0.2, 1.0, 5.0),
        ] {
            let world = |[x, y, z]: [f32; 3]| turn.rotate_vec3(Vec3::new(x, y, z) * scale);
            let [a, b, c] = points.map(world);
            let normal = (b - a).cross(c - a).normalize();
            let shape = Shape::Mesh {
                mesh: mesh.clone(),
                scale,
                two_sided: true,
            };
            let center = turn.rotate_vec3(shape.center()).as_dvec3();
            let at = (a + b + c) / 3.0;
            for side in [1.0, -1.0] {
                let from = at + (normal * 2.0 + (b - a).normalize()) * side;
                let ray = Ray::new(from.as_dvec3(), at - from);
                let (t, n) = shape.raycast(center, turn, ray, 9.0).unwrap();
                assert!((t - (at - from).length()).abs() < 1e-4, "{scale:?}: {t}");
                assert!((n - normal * side).length() < 1e-4, "{scale:?}: {n:?}");
            }
        }
    }

    #[test]
    fn ray_enters_a_capsule_where_its_surface_is() {
        let turn = Quat::from_axis_angle(Vec3::new(1.0, 2.0, 0.5).normalize(), 0.9);
        let axis = turn.rotate_vec3(Vec3::Y);
        let shape = Shape::Capsule {
            half: 1.0,
            radius: 0.3,
        };
        let gap = |p: Vec3| (p - axis * p.dot(axis).clamp(-1.0, 1.0)).length() - 0.3;
        let center = DVec3::new(5e4, 0.0, -3e4);
        let (mut hits, mut misses) = (0, 0);
        let mut rnd = crate::narrow::tests::random();
        for i in 0..3000 {
            let mut vec = || Vec3::new(rnd(), rnd(), rnd());
            let (from, to) = (vec().normalize() * 30.0, vec() * 1.5);
            let ray = Ray::new(center + from.as_dvec3(), to - from);
            let from = (ray.origin - center).as_vec3();
            if let Some((t, n)) = shape.raycast(center, turn, ray, 50.0) {
                assert!(n.dot(ray.dir) < 0.01, "{i}: {n:?}");
                hits += 1;
                assert!(gap(from + ray.dir * t).abs() < 1e-3, "{i}");
                assert!(gap(from + ray.dir * (t - 0.05)) > 0.0, "{i}");
            } else {
                misses += 1;
                let steps = (0..1200).map(|k| gap(from + ray.dir * (28.0 + k as f32 * 0.004)));
                assert!(steps.fold(f32::MAX, f32::min) > -1e-3, "{i}");
            }
        }
        assert!(hits > 300 && misses > 300, "{hits} {misses}");
        let inside = Ray::new(center + (axis * 0.5).as_dvec3(), axis);
        assert_eq!(shape.raycast(center, turn, inside, 50.0).unwrap().0, 0.0);
    }
}
