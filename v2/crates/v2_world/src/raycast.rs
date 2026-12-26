use crate::{BlockId, VoxelWorld};
use v2_math::{DVec3, IVec3, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoxelHit {
    pub block: IVec3,
    pub normal: IVec3,
    pub distance: f32,
    pub block_id: BlockId,
}

/// Nearest solid block along a ray.
pub fn raycast_voxels(
    world: &VoxelWorld,
    origin: DVec3,
    dir: Vec3,
    max_dist: f32,
) -> Option<VoxelHit> {
    raycast_blocks(world, origin, dir, max_dist, |id| world.blocks.is_solid(id))
}

/// Amanatides-Woo 3D DDA traversal up to the first block accepted by `hits`.
pub fn raycast_blocks(
    world: &VoxelWorld,
    origin: DVec3,
    dir: Vec3,
    max_dist: f32,
    hits: impl Fn(BlockId) -> bool,
) -> Option<VoxelHit> {
    let dir = dir.normalize_or_zero();
    if dir.length_sq() < 1e-8 || max_dist <= 0.0 {
        return None;
    }

    let mut cell = origin.floor();
    let step_x = if dir.x >= 0.0 { 1 } else { -1 };
    let step_y = if dir.y >= 0.0 { 1 } else { -1 };
    let step_z = if dir.z >= 0.0 { 1 } else { -1 };

    let inv_x = if dir.x.abs() > 1e-8 {
        (1.0 / dir.x.abs()) as f64
    } else {
        f64::INFINITY
    };
    let inv_y = if dir.y.abs() > 1e-8 {
        (1.0 / dir.y.abs()) as f64
    } else {
        f64::INFINITY
    };
    let inv_z = if dir.z.abs() > 1e-8 {
        (1.0 / dir.z.abs()) as f64
    } else {
        f64::INFINITY
    };

    let mut t_max_x = if step_x > 0 {
        (cell.x as f64 + 1.0 - origin.x) * inv_x
    } else {
        (origin.x - cell.x as f64) * inv_x
    };
    let mut t_max_y = if step_y > 0 {
        (cell.y as f64 + 1.0 - origin.y) * inv_y
    } else {
        (origin.y - cell.y as f64) * inv_y
    };
    let mut t_max_z = if step_z > 0 {
        (cell.z as f64 + 1.0 - origin.z) * inv_z
    } else {
        (origin.z - cell.z as f64) * inv_z
    };

    let mut t = 0.0f64;
    let mut normal = IVec3::ZERO;
    let limit = max_dist as f64;

    for _ in 0..512 {
        let id = world.get_block(cell);
        if hits(id) && t > 0.0 {
            return Some(VoxelHit {
                block: cell,
                normal,
                distance: t as f32,
                block_id: id,
            });
        }
        if t_max_x < t_max_y && t_max_x < t_max_z {
            t = t_max_x;
            t_max_x += inv_x;
            cell.x += step_x;
            normal = IVec3::new(-step_x, 0, 0);
        } else if t_max_y < t_max_z {
            t = t_max_y;
            t_max_y += inv_y;
            cell.y += step_y;
            normal = IVec3::new(0, -step_y, 0);
        } else {
            t = t_max_z;
            t_max_z += inv_z;
            cell.z += step_z;
            normal = IVec3::new(0, 0, -step_z);
        }
        if t > limit {
            break;
        }
    }
    None
}
