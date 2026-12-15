//! Throwaway per-workload cost probe for the chunk mesher.
use std::hint::black_box;
use std::time::Instant;

use voxy_core::{CancelToken, ChunkPos};
use voxy_mesher::{HALO_OFFSETS, MeshStamp, MeshingInput, build_mesh};
use voxy_runtime::build_procedural_scene;
use voxy_world::{VoxelView, World};

fn main() {
    let scene = build_procedural_scene(0x56_4f_58_59, 1).expect("bootstrap scene");
    let world: World = scene.world;
    let registry = world.registry_handle();
    let token = CancelToken::new();
    let inputs: Vec<MeshingInput> = scene
        .chunks
        .iter()
        .map(|chunk| {
            let pos = chunk.pos;
            let center = world.chunk(pos).unwrap();
            let neighbors = std::array::from_fn(|index| {
                let offset = HALO_OFFSETS[index];
                world.chunk(ChunkPos {
                    x: pos.x + i64::from(offset.dx),
                    y: pos.y + i64::from(offset.dy),
                    z: pos.z + i64::from(offset.dz),
                })
            });
            MeshingInput {
                stamp: MeshStamp {
                    center: center.revision,
                    halo: [None; 26],
                    registry_epoch: 1,
                    mesher_epoch: 1,
                },
                center,
                neighbors,
                registry: registry.clone(),
            }
        })
        .collect();
    let rounds: u64 = std::env::var("VOXY_MESH_PROBE_ROUNDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(200);
    let mut checksum = 0_u64;
    let start = Instant::now();
    for _ in 0..rounds {
        for input in &inputs {
            let mesh = build_mesh(black_box(input), &token).unwrap();
            checksum = checksum.wrapping_add(mesh.quad_count() as u64);
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "mesh rounds={rounds} chunks={} ns_per_chunk={:.1} checksum={checksum:016x}",
        inputs.len(),
        elapsed * 1e9 / (rounds as f64 * inputs.len() as f64)
    );
}
