//! Throwaway cost probe for the cross-seam lighting pass.
use std::hint::black_box;
use std::time::Instant;

use voxy_core::{CancelToken, ChunkPos};
use voxy_lighting::{
    LightStamp, LightVolume, LightingBudget, LightingInput, LightingScratch,
    build_light_with_neighbor_volumes, build_light_with_scratch,
};
use voxy_runtime::build_procedural_scene;
use voxy_world::{VoxelView, World};

fn main() {
    let scene = build_procedural_scene(0x56_4f_58_59, 1).expect("bootstrap scene");
    let world: World = scene.world;
    let registry = world.registry_handle();
    let token = CancelToken::new();
    let mut scratch = LightingScratch::new();

    let positions: Vec<ChunkPos> = scene.chunks.iter().map(|chunk| chunk.pos).collect();
    let inputs: Vec<LightingInput> = positions
        .iter()
        .map(|&pos| {
            let center = world.chunk(pos).unwrap();
            let faces = [
                ChunkPos { x: pos.x - 1, ..pos },
                ChunkPos { x: pos.x + 1, ..pos },
                ChunkPos { y: pos.y - 1, ..pos },
                ChunkPos { y: pos.y + 1, ..pos },
                ChunkPos { z: pos.z - 1, ..pos },
                ChunkPos { z: pos.z + 1, ..pos },
            ];
            let neighbors = faces.map(|neighbor| world.chunk(neighbor));
            let stamp_faces = neighbors
                .each_ref()
                .map(|snapshot| snapshot.as_ref().map(|snapshot| snapshot.revision));
            LightingInput {
                stamp: LightStamp {
                    center: center.revision,
                    faces: stamp_faces,
                    registry_epoch: 1,
                    lighting_epoch: 1,
                },
                center,
                neighbors,
                registry: registry.clone(),
                sky_from_above: true,
            }
        })
        .collect();

    let solved: Vec<LightVolume> = inputs
        .iter()
        .map(|input| {
            build_light_with_scratch(input, LightingBudget::default(), &token, &mut scratch).unwrap()
        })
        .collect();
    let neighbor_lights: Vec<[Option<&LightVolume>; 6]> = positions
        .iter()
        .map(|&pos| {
            let faces = [
                ChunkPos { x: pos.x - 1, ..pos },
                ChunkPos { x: pos.x + 1, ..pos },
                ChunkPos { y: pos.y - 1, ..pos },
                ChunkPos { y: pos.y + 1, ..pos },
                ChunkPos { z: pos.z - 1, ..pos },
                ChunkPos { z: pos.z + 1, ..pos },
            ];
            faces.map(|neighbor| {
                positions
                    .iter()
                    .position(|candidate| *candidate == neighbor)
                    .map(|index| &solved[index])
            })
        })
        .collect();

    let rounds: u64 = std::env::var("VOXY_SEAM_PROBE_ROUNDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(200);
    let mut checksum = 0_u64;
    let start = Instant::now();
    for _ in 0..rounds {
        for (index, input) in inputs.iter().enumerate() {
            let light = build_light_with_neighbor_volumes(
                black_box(input),
                &neighbor_lights[index],
                LightingBudget::default(),
                &token,
                &mut scratch,
            )
            .unwrap();
            for (x, y, z) in [(0_u8, 0_u8, 0_u8), (16, 16, 16), (31, 31, 31), (5, 9, 13)] {
                let index = voxy_core::LocalPos::new(x, y, z).unwrap().index();
                checksum = checksum
                    .wrapping_mul(31)
                    .wrapping_add(u64::from(light.packed(index)));
            }
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "seam rounds={rounds} chunks={} ns_per_chunk={:.1} checksum={checksum:016x}",
        inputs.len(),
        elapsed * 1e9 / (rounds as f64 * inputs.len() as f64)
    );
}
