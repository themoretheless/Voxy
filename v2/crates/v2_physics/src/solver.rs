use crate::{BoxCollider, CharacterController, RigidBody};
use v2_ecs::{Entity, TransformComponent, World};
use v2_math::{Aabb, DVec3, IVec3, Ray, Vec3};
use v2_world::{VoxelHit, VoxelWorld, raycast_voxels};

const GRAVITY: f32 = -20.0;
const EPS: f32 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickHit {
    Entity { entity: Entity, distance: f32 },
    Voxel(VoxelHit),
}

fn collect_static_aabbs(world: &World) -> Vec<Aabb> {
    let mut out = Vec::new();
    for (entity, col) in world.iter::<BoxCollider>() {
        if !col.is_static {
            continue;
        }
        if let Some(tr) = world.get::<TransformComponent>(entity) {
            out.push(Aabb::from_center_half(
                tr.position.as_vec3(),
                col.half_extents * tr.scale,
            ));
        }
    }
    out
}

fn collect_overlapping_solid_aabbs(
    aabb: Aabb,
    voxels: &VoxelWorld,
    statics: &[Aabb],
    out: &mut Vec<Aabb>,
) {
    out.clear();
    let min_x = (aabb.min.x.floor() as i32) - 1;
    let max_x = (aabb.max.x.ceil() as i32) + 1;
    let min_y = (aabb.min.y.floor() as i32) - 1;
    let max_y = (aabb.max.y.ceil() as i32) + 1;
    let min_z = (aabb.min.z.floor() as i32) - 1;
    let max_z = (aabb.max.z.ceil() as i32) + 1;

    for y in min_y..=max_y {
        for z in min_z..=max_z {
            for x in min_x..=max_x {
                if voxels.is_solid(IVec3::new(x, y, z)) {
                    let bmin = Vec3::new(x as f32, y as f32, z as f32);
                    out.push(Aabb::new(bmin, bmin + Vec3::ONE));
                }
            }
        }
    }
    for &s in statics {
        if aabb.intersects(s) {
            out.push(s);
        }
    }
}

/// Axis-separated swept AABB move returning `(new_center, hit_axes, grounded)`.
pub fn resolve_aabb_move(
    center: DVec3,
    half: Vec3,
    delta: Vec3,
    voxels: &VoxelWorld,
    statics: &[Aabb],
) -> (DVec3, [bool; 3], bool) {
    let mut pos = center.as_vec3();
    let mut hit = [false; 3];
    let mut grounded = false;
    let mut obstacles = Vec::new();

    // Move Y first, then X, then Z for stable stepping/grounding.
    for axis in [1usize, 0, 2] {
        let mut d = [delta.x, delta.y, delta.z][axis];
        if d.abs() < 1e-7 {
            continue;
        }
        let mut swept = Aabb::from_center_half(pos, half);
        if axis == 0 {
            if d > 0.0 {
                swept.max.x += d;
            } else {
                swept.min.x += d;
            }
        } else if axis == 1 {
            if d > 0.0 {
                swept.max.y += d;
            } else {
                swept.min.y += d;
            }
        } else if d > 0.0 {
            swept.max.z += d;
        } else {
            swept.min.z += d;
        }

        collect_overlapping_solid_aabbs(swept, voxels, statics, &mut obstacles);
        let cur = Aabb::from_center_half(pos, half);

        for obs in &obstacles {
            let overlap_x = cur.max.x > obs.min.x + EPS && cur.min.x < obs.max.x - EPS;
            let overlap_y = cur.max.y > obs.min.y + EPS && cur.min.y < obs.max.y - EPS;
            let overlap_z = cur.max.z > obs.min.z + EPS && cur.min.z < obs.max.z - EPS;

            match axis {
                0 if overlap_y && overlap_z => {
                    if d > 0.0 && cur.max.x <= obs.min.x + EPS {
                        let allowed = (obs.min.x - cur.max.x - EPS).max(0.0);
                        if allowed < d {
                            d = allowed;
                            hit[0] = true;
                        }
                    } else if d < 0.0 && cur.min.x >= obs.max.x - EPS {
                        let allowed = (obs.max.x - cur.min.x + EPS).min(0.0);
                        if allowed > d {
                            d = allowed;
                            hit[0] = true;
                        }
                    }
                }
                1 if overlap_x && overlap_z => {
                    if d > 0.0 && cur.max.y <= obs.min.y + EPS {
                        let allowed = (obs.min.y - cur.max.y - EPS).max(0.0);
                        if allowed < d {
                            d = allowed;
                            hit[1] = true;
                        }
                    } else if d < 0.0 && cur.min.y >= obs.max.y - EPS {
                        let allowed = (obs.max.y - cur.min.y + EPS).min(0.0);
                        if allowed > d {
                            d = allowed;
                            hit[1] = true;
                            grounded = true;
                        }
                    }
                }
                2 if overlap_x && overlap_y => {
                    if d > 0.0 && cur.max.z <= obs.min.z + EPS {
                        let allowed = (obs.min.z - cur.max.z - EPS).max(0.0);
                        if allowed < d {
                            d = allowed;
                            hit[2] = true;
                        }
                    } else if d < 0.0 && cur.min.z >= obs.max.z - EPS {
                        let allowed = (obs.max.z - cur.min.z + EPS).min(0.0);
                        if allowed > d {
                            d = allowed;
                            hit[2] = true;
                        }
                    }
                }
                _ => {}
            }
        }

        match axis {
            0 => pos.x += d,
            1 => pos.y += d,
            _ => pos.z += d,
        }
    }

    (pos.as_dvec3(), hit, grounded)
}

pub fn step_physics(world: &mut World, voxels: &VoxelWorld, dt: f32) {
    let dt = dt.clamp(0.0, 0.05);
    let statics = collect_static_aabbs(world);

    // Step CharacterControllers.
    let chars: Vec<(Entity, CharacterController)> = world
        .iter::<CharacterController>()
        .map(|(e, &c)| (e, c))
        .collect();
    for (entity, mut cc) in chars {
        let Some(pos) = world.get::<TransformComponent>(entity).map(|t| t.position) else {
            continue;
        };
        cc.velocity.y += GRAVITY * dt;
        let delta = cc.velocity * dt;
        let (next_pos, hit, grounded) =
            resolve_aabb_move(pos, cc.half_extents, delta, voxels, &statics);
        if hit[0] {
            cc.velocity.x = 0.0;
        }
        if hit[1] {
            cc.velocity.y = 0.0;
        }
        if hit[2] {
            cc.velocity.z = 0.0;
        }
        cc.grounded = grounded;
        if let Some(tr) = world.get_mut::<TransformComponent>(entity) {
            tr.position = next_pos;
        }
        if let Some(dst) = world.get_mut::<CharacterController>(entity) {
            *dst = cc;
        }
    }

    // Step dynamic RigidBodies.
    let bodies: Vec<(Entity, RigidBody, Vec3)> = world
        .iter::<RigidBody>()
        .filter_map(|(e, &rb)| {
            let col = world.get::<BoxCollider>(e)?;
            (!col.is_static).then_some((e, rb, col.half_extents))
        })
        .collect();
    for (entity, mut rb, half) in bodies {
        let Some(pos) = world.get::<TransformComponent>(entity).map(|t| t.position) else {
            continue;
        };
        rb.velocity.y += GRAVITY * rb.gravity_scale * dt;
        let (next_pos, hit, grounded) =
            resolve_aabb_move(pos, half, rb.velocity * dt, voxels, &statics);
        if hit[0] {
            rb.velocity.x *= -rb.restitution;
        }
        if hit[1] {
            if rb.velocity.y.abs() < 0.8 {
                rb.velocity.y = 0.0;
            } else {
                rb.velocity.y *= -rb.restitution;
            }
        }
        if hit[2] {
            rb.velocity.z *= -rb.restitution;
        }
        if grounded {
            rb.velocity.x *= 0.86;
            rb.velocity.z *= 0.86;
        }
        rb.grounded = grounded;
        if let Some(tr) = world.get_mut::<TransformComponent>(entity) {
            tr.position = next_pos;
        }
        if let Some(dst) = world.get_mut::<RigidBody>(entity) {
            *dst = rb;
        }
    }
}

/// Casts a ray against both ECS entities (with `BoxCollider`) and `VoxelWorld`, returning the closest hit.
pub fn pick_entity_or_voxel(
    world: &World,
    voxels: &VoxelWorld,
    ray: Ray,
    max_dist: f32,
) -> Option<PickHit> {
    let mut best: Option<PickHit> =
        raycast_voxels(voxels, ray.origin, ray.dir, max_dist).map(PickHit::Voxel);

    for (entity, col) in world.iter::<BoxCollider>() {
        let Some(tr) = world.get::<TransformComponent>(entity) else {
            continue;
        };
        let aabb = Aabb::from_center_half(tr.position.as_vec3(), col.half_extents * tr.scale);
        let limit = match best {
            Some(PickHit::Entity { distance, .. }) => distance,
            Some(PickHit::Voxel(v)) => v.distance,
            None => max_dist,
        };
        if let Some(dist) = aabb.intersect_ray(ray, limit) {
            best = Some(PickHit::Entity {
                entity,
                distance: dist,
            });
        }
    }
    best
}
