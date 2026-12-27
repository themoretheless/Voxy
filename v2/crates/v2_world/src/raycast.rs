use crate::{BlockId, ChunkPos, VoxelWorld};
use v2_math::{DVec3, IVec3, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoxelHit {
    pub block: IVec3,
    pub normal: IVec3,
    pub distance: f32,
    pub block_id: BlockId,
}

/// Most cells that a ray goes through. It would never end in an empty world without a limit.
const CELLS: usize = 4096;

/// Nearest solid block along a ray. It looks more than 2 km far at most, and finds nothing beyond the
/// loaded terrain, see `loaded_way`.
pub fn raycast_voxels(
    world: &VoxelWorld,
    origin: DVec3,
    dir: Vec3,
    max_dist: f32,
) -> Option<VoxelHit> {
    let hits = |id| world.blocks.is_solid(id);
    cast(world, origin, dir, max_dist, false, hits)
}

/// Traversal up to the first block accepted by `hits`. Terrain that is not loaded does not stop it,
/// so a tool finds what is loaded also from far outside.
pub fn raycast_blocks(
    world: &VoxelWorld,
    origin: DVec3,
    dir: Vec3,
    max_dist: f32,
    hits: impl Fn(BlockId) -> bool,
) -> Option<VoxelHit> {
    cast(world, origin, dir, max_dist, true, hits)
}

fn cast(
    world: &VoxelWorld,
    origin: DVec3,
    dir: Vec3,
    max_dist: f32,
    beyond: bool,
    hits: impl Fn(BlockId) -> bool,
) -> Option<VoxelHit> {
    let mut hit = None;
    walk(origin, dir, max_dist, |block, normal, t| {
        if !beyond && !world.is_loaded(ChunkPos::from_block(block).0) {
            return false;
        }
        let block_id = world.get_block(block);
        if hits(block_id) && t > 0.0 {
            hit = Some(VoxelHit {
                block,
                normal,
                distance: t as f32,
                block_id,
            });
        }
        hit.is_none()
    });
    hit
}

/// How far a ray gets before it comes to terrain that is not loaded, where anything could be in its
/// way.
pub fn loaded_way(world: &VoxelWorld, origin: DVec3, dir: Vec3, max_dist: f32) -> f32 {
    let mut way = max_dist;
    if world.window().is_some() {
        walk(origin, dir, max_dist, |block, _, t| {
            let is_loaded = world.is_loaded(ChunkPos::from_block(block).0);
            if !is_loaded {
                way = t as f32;
            }
            is_loaded
        });
    }
    way
}

/// How many solid blocks a straight line goes through, up to 8. Those that hold its ends do not
/// count.
pub fn blocks_between(world: &VoxelWorld, from: DVec3, to: DVec3) -> u32 {
    let ends = [from.floor(), to.floor()];
    let mut count = 0;
    let way = (to - from).as_vec3();
    walk(from, way, way.length(), |cell, _, _| {
        let is_solid = world.blocks.is_solid(world.get_block(cell));
        count += (is_solid && !ends.contains(&cell)) as u32;
        count < 8
    });
    count
}

/// Amanatides-Woo 3D DDA: visits cells, with the face where the ray enters and how far away that
/// is, until `visit` has seen enough.
fn walk(origin: DVec3, dir: Vec3, max_dist: f32, mut visit: impl FnMut(IVec3, IVec3, f64) -> bool) {
    let dir = dir.normalize_or_zero();
    if dir.length_sq() < 1e-8 || max_dist <= 0.0 {
        return;
    }

    let mut cell = origin.floor();
    let step_x = if dir.x >= 0.0 { 1 } else { -1 };
    let step_y = if dir.y >= 0.0 { 1 } else { -1 };
    let step_z = if dir.z >= 0.0 { 1 } else { -1 };

    // Length of the ray from one face to the next, and up to the first one. Along the faces it
    // never meets any, not even when it starts on one.
    let start = |origin: f64, cell: i32, dir: f32| {
        if dir.abs() <= 1e-8 {
            return (f64::INFINITY, f64::INFINITY);
        }
        let inv = (1.0 / dir.abs()) as f64;
        let inside = origin - cell as f64;
        (inv, inv * if dir > 0.0 { 1.0 - inside } else { inside })
    };
    let (inv_x, mut t_max_x) = start(origin.x, cell.x, dir.x);
    let (inv_y, mut t_max_y) = start(origin.y, cell.y, dir.y);
    let (inv_z, mut t_max_z) = start(origin.z, cell.z, dir.z);

    let mut t = 0.0f64;
    let mut normal = IVec3::ZERO;
    let limit = max_dist as f64;

    for _ in 0..CELLS {
        if !visit(cell, normal, t) {
            return;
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
            return;
        }
    }
}
