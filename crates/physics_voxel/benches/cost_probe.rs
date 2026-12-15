//! Throwaway cost-attribution probe: isolates chunk resolution, cell reads and DDA arithmetic.
use std::collections::BTreeMap;
use std::sync::Arc;
use std::{hint::black_box, time::Instant};

use voxy_core::WorldEpoch;
use voxy_world::{
    BlockDef, BlockRegistry, BlockStateId, CHUNK_EDGE, CHUNK_VOLUME, ChunkData, ChunkPos,
    CollisionShape, GeneratedChunk, InterfaceGroupId, LocalIndex, MaterialId, Occlusion,
    PalettedBlocks, RenderKind, ResourceKey, VoxelPos, VoxelView, World, WorldLimits,
};

const CHUNKS_X: i64 = 4;
const CHUNKS_Y: i64 = 2;
const CHUNKS_Z: i64 = 4;
const OPS: usize = 4_000_000;

fn registry() -> Arc<BlockRegistry> {
    let mut definitions = vec![
        BlockDef {
            key: ResourceKey::parse("voxy:air").unwrap(),
            render: RenderKind::Invisible,
            occlusion: Occlusion::None,
            collision: CollisionShape::Empty,
            face_materials: [MaterialId(0); 6],
            translucent_interface_group: None,
            emission: 0,
            blast_resistance: 0,
        },
        BlockDef {
            key: ResourceKey::parse("voxy:stone").unwrap(),
            render: RenderKind::Opaque,
            occlusion: Occlusion::FullCube,
            collision: CollisionShape::FullCube,
            face_materials: [MaterialId(1); 6],
            translucent_interface_group: None,
            emission: 0,
            blast_resistance: 20,
        },
    ];
    for level in 1..=8 {
        definitions.push(BlockDef {
            key: ResourceKey::parse(format!("voxy:water_{level}")).unwrap(),
            render: RenderKind::Translucent,
            occlusion: Occlusion::None,
            collision: CollisionShape::Empty,
            face_materials: [MaterialId(2); 6],
            translucent_interface_group: Some(InterfaceGroupId(1)),
            emission: 0,
            blast_resistance: 0,
        });
    }
    Arc::new(BlockRegistry::new(definitions).unwrap())
}

fn terrain_height(x: i64, _z: i64) -> i64 {
    12 + x / 4
}

fn pillar(x: i64, z: i64) -> bool {
    (x * 7 + z * 13) % 17 == 0
}

fn reservoir(x: i64, y: i64, z: i64) -> bool {
    let height = terrain_height(x, z);
    (88..112).contains(&x) && (52..76).contains(&z) && (height..height + 8).contains(&y)
}

fn build_world(registry: &Arc<BlockRegistry>, water: BlockStateId) -> World {
    let stone = registry
        .find(&ResourceKey::parse("voxy:stone").unwrap())
        .unwrap();
    let mut world = World::new(
        WorldEpoch::new(1).unwrap(),
        Arc::clone(registry),
        WorldLimits::default(),
    );
    for cx in 0..CHUNKS_X {
        for cy in 0..CHUNKS_Y {
            for cz in 0..CHUNKS_Z {
                let mut dense = vec![BlockStateId::AIR; CHUNK_VOLUME];
                for ly in 0..CHUNK_EDGE {
                    for lz in 0..CHUNK_EDGE {
                        for lx in 0..CHUNK_EDGE {
                            let (x, y, z) = (
                                cx * CHUNK_EDGE + lx,
                                cy * CHUNK_EDGE + ly,
                                cz * CHUNK_EDGE + lz,
                            );
                            let height = terrain_height(x, z);
                            let index = (lx + CHUNK_EDGE * (lz + CHUNK_EDGE * ly)) as usize;
                            if y < height || (pillar(x, z) && y < height + 3) {
                                dense[index] = stone;
                            } else if reservoir(x, y, z) {
                                dense[index] = water;
                            }
                        }
                    }
                }
                world
                    .insert_generated(GeneratedChunk {
                        pos: ChunkPos { x: cx, y: cy, z: cz },
                        data: ChunkData {
                            blocks: PalettedBlocks::from_dense(dense).unwrap(),
                            block_data: BTreeMap::new(),
                        },
                    })
                    .unwrap();
            }
        }
    }
    world
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn range(&mut self, span: u64) -> i64 {
        (self.next() % span) as i64
    }
    fn unit(&mut self) -> f64 {
        (self.next() % 10_007) as f64 / 10_007.0
    }
}

fn time_ns(label: &str, mut operation: impl FnMut()) {
    for _ in 0..2 {
        operation();
    }
    let mut best = f64::MAX;
    for _ in 0..5 {
        let start = Instant::now();
        operation();
        let elapsed = start.elapsed().as_nanos() as f64 / OPS as f64;
        if elapsed < best {
            best = elapsed;
        }
    }
    println!("{label} {best:.3} ns/op");
}

fn main() {
    let registry = registry();
    let water = registry
        .find(&ResourceKey::parse("voxy:water_8").unwrap())
        .unwrap();
    let world = build_world(&registry, water);

    let mut lcg = Lcg(0x5eed_0003);
    let chunk_positions: Vec<ChunkPos> = (0..OPS)
        .map(|_| ChunkPos {
            x: lcg.range(CHUNKS_X as u64),
            y: lcg.range(CHUNKS_Y as u64),
            z: lcg.range(CHUNKS_Z as u64),
        })
        .collect();
    let locals: Vec<LocalIndex> = (0..OPS)
        .map(|_| LocalIndex::new(lcg.range(CHUNK_VOLUME as u64) as u16).unwrap())
        .collect();

    let snapshot = world.chunk(ChunkPos { x: 1, y: 0, z: 1 }).unwrap();
    println!(
        "chunk representation: {:?}",
        match &snapshot.data.blocks {
            PalettedBlocks::Uniform(_) => "uniform",
            PalettedBlocks::Direct(_) => "direct",
            PalettedBlocks::Packed { bits_per_index, .. } => {
                println!("bits_per_index {bits_per_index}");
                "packed"
            }
        }
    );

    let mut sink = 0_u64;
    time_ns("world_chunk_lookup", || {
        for position in &chunk_positions {
            if let Some(found) = black_box(&world).chunk(*position) {
                sink = sink.wrapping_add(found.revision.get());
            }
        }
    });
    time_ns("packed_cell_read", || {
        let blocks = &snapshot.data.blocks;
        for local in &locals {
            sink = sink.wrapping_add(blocks.get(*local).get() as u64);
        }
    });
    time_ns("dda_step_arithmetic", || {
        let mut next = [1.3_f64, 2.1, 0.7];
        let delta = [0.37_f64, 0.61, 0.93];
        let step = [1_i64, -1, 1];
        let mut voxel = [40_i64, 20, 60];
        let mut distance = 0.0;
        for index in &locals {
            let axis = if next[0] <= next[1] && next[0] <= next[2] {
                0
            } else if next[1] <= next[2] {
                1
            } else {
                2
            };
            distance = next[axis];
            next[axis] += delta[axis];
            voxel[axis] = voxel[axis].checked_add(step[axis]).unwrap();
            sink = sink.wrapping_add(distance.to_bits() ^ voxel[axis] as u64 ^ index.get() as u64);
        }
    });
    let (bits, palette, words) = match &snapshot.data.blocks {
        PalettedBlocks::Packed {
            bits_per_index,
            palette,
            words,
        } => (usize::from(*bits_per_index), palette, words),
        _ => panic!("expected packed"),
    };
    let mask = (1_u64 << bits) - 1;
    let origins: Vec<([i64; 3], [f64; 3], [f64; 3])> = (0..OPS)
        .map(|_| {
            let mut local = [0_i64; 3];
            for value in &mut local {
                *value = lcg.range(CHUNK_EDGE as u64);
            }
            let offset = [
                lcg.unit(),
                lcg.unit(),
                lcg.unit(),
            ];
            let direction = [
                lcg.unit() * 2.0 - 1.0,
                lcg.unit() * 1.2 - 0.9,
                lcg.unit() * 2.0 - 1.0,
            ];
            (local, offset, direction)
        })
        .collect();
    time_ns("dda_packed_floor", || {
        for (local, offset, direction) in &origins {
            let length = (direction[0] * direction[0]
                + direction[1] * direction[1]
                + direction[2] * direction[2])
            .sqrt();
            let direction = direction.map(|value| value / length);
            let delta = direction.map(|value| {
                if value == 0.0 {
                    f64::INFINITY
                } else {
                    1.0 / value.abs()
                }
            });
            let mut next = [
                if direction[0] > 0.0 {
                    (1.0 - offset[0]) * delta[0]
                } else {
                    offset[0] * delta[0]
                },
                if direction[1] > 0.0 {
                    (1.0 - offset[1]) * delta[1]
                } else {
                    offset[1] * delta[1]
                },
                if direction[2] > 0.0 {
                    (1.0 - offset[2]) * delta[2]
                } else {
                    offset[2] * delta[2]
                },
            ];
            let mut local = *local;
            let mut hits = 0_u32;
            for _ in 0..16 {
                let index = (local[0] | (local[2] << 5) | (local[1] << 10)) as usize;
                let bit = index * bits;
                let word = bit >> 6;
                let shift = bit & 63;
                let mut value = words[word] >> shift;
                if shift + bits > 64 {
                    value |= words[word + 1] << (64 - shift);
                }
                if palette[(value & mask) as usize] != BlockStateId::AIR {
                    hits += 1;
                    break;
                }
                let axis = if next[0] <= next[1] && next[0] <= next[2] {
                    0
                } else if next[1] <= next[2] {
                    1
                } else {
                    2
                };
                next[axis] += delta[axis];
                local[axis] += if direction[axis] < 0.0 { -1 } else { 1 };
                if local[axis] < 0 || local[axis] > 31 {
                    break;
                }
            }
            sink = sink.wrapping_add(u64::from(hits));
        }
    });
    println!("sink {sink}");
}
