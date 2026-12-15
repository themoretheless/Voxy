//! Throwaway profiling probe for the voxel raycast hot loop.
//!
//! Builds the same world and query set as `voxel_queries`, reports the DDA step
//! distribution and then repeats the raycast workload long enough for `sample`.
use std::collections::BTreeMap;
use std::sync::Arc;
use std::{hint::black_box, time::Instant};

use physics_voxel::{RayOrigin, RaycastConfig, RaycastResult, raycast};
use voxy_core::WorldEpoch;
use voxy_world::{
    BlockDef, BlockRegistry, BlockStateId, CHUNK_EDGE, CHUNK_VOLUME, ChunkData, ChunkPos,
    CollisionShape, GeneratedChunk, InterfaceGroupId, MaterialId, Occlusion, PalettedBlocks,
    RenderKind, ResourceKey, VoxelPos, VoxelView, World, WorldLimits,
};

const CHUNKS_X: i64 = 4;
const CHUNKS_Y: i64 = 2;
const CHUNKS_Z: i64 = 4;
const RAYCAST_CALLS: usize = 10_000;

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

fn state(registry: &BlockRegistry, name: &str) -> BlockStateId {
    registry
        .find(&ResourceKey::parse(format!("voxy:{name}")).unwrap())
        .unwrap()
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
    let stone = state(registry, "stone");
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

fn queries() -> Vec<(RayOrigin, [f64; 3])> {
    let mut lcg = Lcg(0x5eed_0002);
    (0..RAYCAST_CALLS)
        .map(|_| {
            let x = lcg.range(128);
            let z = lcg.range(128);
            let y = terrain_height(x, z) + 4 + lcg.range(12);
            let origin = RayOrigin {
                voxel: VoxelPos { x, y, z },
                offset: [lcg.unit() * 0.999, lcg.unit() * 0.999, lcg.unit() * 0.999],
            };
            let direction = [
                lcg.unit() * 2.0 - 1.0,
                lcg.unit() * 1.2 - 0.9,
                lcg.unit() * 2.0 - 1.0,
            ];
            (origin, direction)
        })
        .collect()
}

fn steps_for(world: &World, origin: RayOrigin, direction: [f64; 3], config: RaycastConfig) -> u32 {
    let full = raycast(world, origin, direction, config).unwrap();
    let exhausted = matches!(full, RaycastResult::StepBudgetExhausted);
    let mut low = 1_u32;
    let mut high = config.max_steps;
    while low < high {
        let mid = low + (high - low) / 2;
        let result = raycast(
            world,
            origin,
            direction,
            RaycastConfig {
                max_distance: config.max_distance,
                max_steps: mid,
            },
        )
        .unwrap();
        let same = if exhausted {
            matches!(result, RaycastResult::StepBudgetExhausted)
        } else {
            result == full
        };
        if same {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    low
}

#[inline(never)]
fn raycast_world(
    world: &World,
    origin: RayOrigin,
    direction: [f64; 3],
    config: RaycastConfig,
) -> Result<RaycastResult, physics_voxel::RaycastError> {
    raycast(world, origin, direction, config)
}

fn main() {
    let registry = registry();
    let water = state(&registry, "water_8");
    let world = build_world(&registry, water);
    let queries = queries();
    let config = RaycastConfig {
        max_distance: std::env::var("VOXY_PROBE_MAX_DISTANCE")
            .ok()
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(96.0),
        max_steps: std::env::var("VOXY_PROBE_MAX_STEPS")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(128),
    };

    if std::env::var_os("VOXY_PROBE_COUNTS").is_some() {
        let (mut steps_total, mut crossings_total, mut hits) = (0_u64, 0_u64, 0_u64);
        for &(origin, direction) in &queries {
            let length = (direction[0] * direction[0]
                + direction[1] * direction[1]
                + direction[2] * direction[2])
            .sqrt();
            let direction = direction.map(|value| value / length);
            let step = direction.map(|value| if value < 0.0 { -1_i64 } else { 1_i64 });
            let delta = direction.map(|value| {
                if value == 0.0 {
                    f64::INFINITY
                } else {
                    1.0 / value.abs()
                }
            });
            let mut next: [f64; 3] = std::array::from_fn(|axis: usize| {
                if direction[axis] > 0.0 {
                    (1.0 - origin.offset[axis]) * delta[axis]
                } else if direction[axis] < 0.0 {
                    origin.offset[axis] * delta[axis]
                } else {
                    f64::INFINITY
                }
            });
            let mut voxel = origin.voxel;
            let mut chunk = voxy_core::split_voxel(voxel).0;
            let mut budget = config.max_steps;
            let mut steps = 0_u64;
            let mut crossings = 0_u64;
            loop {
                if let voxy_world::Sample::Loaded(block) = world.sample(voxel) {
                    if block != BlockStateId::AIR {
                        hits += 1;
                        break;
                    }
                } else {
                    break;
                }
                if budget == 0 {
                    break;
                }
                budget -= 1;
                let axis = if next[0] <= next[1] && next[0] <= next[2] {
                    0
                } else if next[1] <= next[2] {
                    1
                } else {
                    2
                };
                let distance = next[axis];
                if distance > config.max_distance {
                    break;
                }
                next[axis] += delta[axis];
                match axis {
                    0 => voxel.x += step[0],
                    1 => voxel.y += step[1],
                    _ => voxel.z += step[2],
                }
                steps += 1;
                let moved = voxy_core::split_voxel(voxel).0;
                if moved != chunk {
                    chunk = moved;
                    crossings += 1;
                }
            }
            steps_total += steps;
            crossings_total += crossings;
        }
        println!(
            "steps/ray {:.2} crossings/ray {:.2} hits {} of {}",
            steps_total as f64 / RAYCAST_CALLS as f64,
            crossings_total as f64 / RAYCAST_CALLS as f64,
            hits,
            RAYCAST_CALLS
        );
        return;
    }

    if std::env::var_os("VOXY_PROBE_STEPS").is_some() {
        let mut steps: Vec<u32> = queries
            .iter()
            .map(|&(origin, direction)| steps_for(&world, origin, direction, config))
            .collect();
        steps.sort_unstable();
        let total: u64 = steps.iter().map(|&value| u64::from(value)).sum();
        println!(
            "steps min {} p50 {} p95 {} max {} mean {:.2} total {}",
            steps[0],
            steps[steps.len() / 2],
            steps[steps.len() * 95 / 100],
            steps[steps.len() - 1],
            total as f64 / steps.len() as f64,
            total
        );
        return;
    }

    let seconds = std::env::var("VOXY_PROBE_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(10);
    let fixed_rounds = std::env::var("VOXY_PROBE_ROUNDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    let start = Instant::now();
    let mut rounds = 0_u64;
    let mut checksum = 0_u64;
    while match fixed_rounds {
        Some(limit) => rounds < limit,
        None => start.elapsed().as_secs() < seconds,
    } {
        for &(origin, direction) in &queries {
            let result = raycast_world(
                black_box(&world),
                black_box(origin),
                black_box(direction),
                config,
            )
            .unwrap();
            if let RaycastResult::Hit(hit) = result {
                checksum = checksum
                    .wrapping_mul(0x0100_0000_01b3)
                    .wrapping_add(hit.pos.x as u64)
                    .wrapping_add(hit.distance.to_bits());
            }
        }
        rounds += 1;
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "rounds {rounds} checksum {checksum:016x} ns_per_ray {:.1}",
        elapsed * 1e9 / (rounds as f64 * RAYCAST_CALLS as f64)
    );
}
