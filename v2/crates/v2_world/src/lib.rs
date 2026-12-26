//! Voxel world chunks, greedy mesher with baked vertex AO, and 3D DDA raycasting.

mod block;
mod chunk;
mod mesher;
mod raycast;
mod world;

pub use block::{BlockDef, BlockId, BlockRegistry};
pub use chunk::{CHUNK_SIZE, CHUNK_VOLUME, Chunk, ChunkPos};
pub use mesher::{ChunkMesh, VoxelVertex, mesh_chunk};
pub use raycast::{VoxelHit, raycast_blocks, raycast_voxels};
pub use world::VoxelWorld;

#[cfg(test)]
mod tests {
    use super::*;
    use v2_math::{DVec3, IVec3, Vec3};

    #[test]
    fn greedy_mesher_merges_flat_chunk_layer() {
        let mut world = VoxelWorld::new();
        for x in 0..16 {
            for z in 0..16 {
                world.set_block(IVec3::new(x, 0, z), BlockId::STONE);
            }
        }
        let mesh = mesh_chunk(&world, ChunkPos::new(0, 0, 0)).unwrap();
        // Top (+Y) and bottom (-Y) merge into 1 quad each; 4 outer sides merge into 1 quad each = 6 quads total!
        assert_eq!(
            mesh.quad_count(),
            6,
            "expected 6 greedy quads, got {}",
            mesh.quad_count()
        );
    }

    #[test]
    fn mesher_culls_faces_across_chunk_boundary() {
        let mut world = VoxelWorld::new();
        world.set_block(IVec3::new(15, 4, 4), BlockId::BRICK);
        world.set_block(IVec3::new(16, 4, 4), BlockId::BRICK);
        let mesh_a = mesh_chunk(&world, ChunkPos::new(0, 0, 0)).unwrap();
        let mesh_b = mesh_chunk(&world, ChunkPos::new(1, 0, 0)).unwrap();
        // Each block has 5 exposed faces instead of 6.
        assert_eq!(mesh_a.quad_count(), 5);
        assert_eq!(mesh_b.quad_count(), 5);
    }

    #[test]
    fn vertex_ao_darkens_inner_corner() {
        let mut world = VoxelWorld::new();
        // Floor slab
        for x in 0..5 {
            for z in 0..5 {
                world.set_block(IVec3::new(x, 0, z), BlockId::STONE);
            }
        }
        // Two walls forming a corner around (2, 1, 2)
        world.set_block(IVec3::new(1, 1, 2), BlockId::STONE);
        world.set_block(IVec3::new(2, 1, 1), BlockId::STONE);
        let mesh = mesh_chunk(&world, ChunkPos::new(0, 0, 0)).unwrap();
        let min_ao = mesh
            .vertices
            .iter()
            .map(|v| v.pbr_ao[2])
            .fold(1.0f32, f32::min);
        let max_ao = mesh
            .vertices
            .iter()
            .map(|v| v.pbr_ao[2])
            .fold(0.0f32, f32::max);
        assert!(min_ao < 0.7, "expected darkened corner AO, got {min_ao}");
        assert!(max_ao > 0.99, "expected open AO 1.0, got {max_ao}");
    }

    #[test]
    fn dda_raycast_hits_exact_block_and_normal() {
        let mut world = VoxelWorld::new();
        world.set_block(IVec3::new(5, 2, 0), BlockId::BRICK);
        let hit = raycast_voxels(&world, DVec3::new(0.5, 2.5, 0.5), Vec3::X, 20.0)
            .expect("should hit brick");
        assert_eq!(hit.block, IVec3::new(5, 2, 0));
        assert_eq!(hit.normal, IVec3::new(-1, 0, 0));
        assert_eq!(hit.block_id, BlockId::BRICK);
    }

    #[test]
    fn sandbox_island_generates_non_empty_chunks() {
        let world = VoxelWorld::generate_sandbox_island();
        assert!(
            world.chunk_count() >= 8,
            "chunk_count = {}",
            world.chunk_count()
        );
        let total_quads: usize = world
            .chunk_positions()
            .filter_map(|p| mesh_chunk(&world, p))
            .map(|m| m.quad_count())
            .sum();
        assert!(total_quads > 100);
    }
}
