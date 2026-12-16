//! Coarse far-macro lighting: transported chunk light, warm block-light fallback and a
//! bounded coarse sun-shadow / horizon march over macro occupancy.
//!
//! Far macro meshes are surface-only; instead of carrying a per-voxel light volume we
//! compute one small [`FarQuadLight`] per meshed quad:
//!
//! * **Sky/block light transport:** when a source canonical chunk has a derived
//!   [`LightVolume`] (resident near-window chunks passed by the app), the air cell adjacent
//!   to the quad samples that chunk's sky/block nibbles directly. For generated/out-of-window
//!   source chunks without a light volume, sky falls back to a bounded vertical-openness
//!   check over macro occupancy and block light to a bounded search for emissive blocks
//!   (`BlockDef::emission`).
//! * **Sun shadow:** a deterministic horizon/occupancy march steps along the near shader's
//!   sun direction over coarse macro cells (at most [`MAX_SUN_STEPS`] cells of the macro's
//!   LOD cell size). A solid macro cell on the ray marks the quad sun-occluded. No
//!   per-voxel rays are traced.
//!
//! The result is a `(sky, block, sun)` byte triple packed by the renderer into a per-quad
//! vertex attribute; an empty light list encodes the legacy "no light data" sentinel and
//! the shader keeps its exact pre-round-27 formulas for that case.

use std::collections::BTreeMap;

use voxy_core::{CHUNK_EDGE, ChunkPos, LocalIndex};
use voxy_lighting::LightVolume;
use voxy_mesher::{ChunkMesh, FaceDir, Quad};
use voxy_world::{
    BlockRegistry, BlockStateId, MACRO_EDGE, MACRO_VOLUME, MacroCells, MacroChunkPos,
};

/// Near/far shared cloud-break sun direction (matches `voxel_photoreal.wgsl`).
pub const FAR_SUN_DIR: [f32; 3] = [0.4214, 0.8228, 0.3813];
/// Maximum coarse macro cells marched along the sun direction per quad sample.
pub const MAX_SUN_STEPS: i32 = 16;
/// Coarse block-light emissive search radius in macro cells.
pub const BLOCK_LIGHT_RADIUS: i32 = 2;
/// Coarse sky exposure under a macro overhang (no vertical sky path).
const OVERHANG_SKY: f32 = 0.22;

/// Per-quad coarse lighting sampled from the macro light field.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FarQuadLight {
    /// Sky exposure 0..255 (maps to near `light.x` / sky-exposure term).
    pub sky: u8,
    /// Warm block light 0..255 (maps to near `light.y` block-light term).
    pub block: u8,
    /// Sun visibility 0..255 (0 = coarse horizon/occupancy shadow, 255 = open).
    pub sun: u8,
}

impl FarQuadLight {
    /// Encodes the light + valid flag into the per-quad `macro_light` vertex word:
    /// bits 0..8 sky, 8..16 block, 16..24 sun, bit 24 valid.
    #[must_use]
    pub const fn encode(self) -> u32 {
        self.sky as u32 | ((self.block as u32) << 8) | ((self.sun as u32) << 16) | (1 << 24)
    }
}

/// Coarse light counts added to [`super::FarLodMetrics`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FarLightMetrics {
    pub quads: usize,
    pub sun_occluded: usize,
    pub block_lit: usize,
    pub sky_open: usize,
}

/// Samples coarse light for every quad of one macro mesh.
pub(crate) struct MacroLightSampler<'a> {
    volumes: &'a BTreeMap<MacroChunkPos, &'a MacroCells>,
    chunk_lights: &'a BTreeMap<ChunkPos, LightVolume>,
    /// Per-macro coarse warm block-light grid (0..255), built once from emissive blocks.
    block_grids: BTreeMap<MacroChunkPos, Vec<u8>>,
    /// Per-macro highest solid local y + 1 for each (x,z) column (0 = empty column).
    column_tops: BTreeMap<MacroChunkPos, Vec<u8>>,
}

impl<'a> MacroLightSampler<'a> {
    pub(crate) fn new(
        volumes: &'a BTreeMap<MacroChunkPos, &'a MacroCells>,
        chunk_lights: &'a BTreeMap<ChunkPos, LightVolume>,
        registry: &'a BlockRegistry,
    ) -> Self {
        let mut column_tops = BTreeMap::new();
        let mut block_grids = BTreeMap::new();
        for (&pos, cells) in volumes {
            let mut tops = vec![0_u8; 32 * 32];
            let mut grid = vec![0_u8; MACRO_VOLUME];
            let mut has_emission = false;
            for y in 0..MACRO_EDGE {
                for z in 0..MACRO_EDGE {
                    for x in 0..MACRO_EDGE {
                        let index = x + MACRO_EDGE * (z + MACRO_EDGE * y);
                        let block = cells[index];
                        if block == BlockStateId::AIR {
                            continue;
                        }
                        let column = x + MACRO_EDGE * z;
                        tops[column] = tops[column].max(u8::try_from(y + 1).unwrap_or(32));
                        let emission = registry.get(block).map_or(0, |def| def.emission);
                        if emission == 0 {
                            continue;
                        }
                        has_emission = true;
                        let base = (f32::from(emission) / 15.0 * 255.0) as u8;
                        grid[index] = grid[index].max(base);
                        // Splat inside this macro only; cross-macro splats are added in a
                        // second pass below from the same source cells.
                    }
                }
            }
            column_tops.insert(pos, tops);
            if has_emission {
                block_grids.insert(pos, grid);
            }
        }
        // Cross-macro emissive splat for the small emission radius (bounded to window macros).
        for &pos in volumes.keys() {
            let Some(source_grid) = block_grids.get(&pos).cloned() else {
                continue;
            };
            for y in 0..MACRO_EDGE {
                for z in 0..MACRO_EDGE {
                    for x in 0..MACRO_EDGE {
                        let index = x + MACRO_EDGE * (z + MACRO_EDGE * y);
                        let base = source_grid[index];
                        if base == 0 {
                            continue;
                        }
                        for dy in -BLOCK_LIGHT_RADIUS..=BLOCK_LIGHT_RADIUS {
                            for dz in -BLOCK_LIGHT_RADIUS..=BLOCK_LIGHT_RADIUS {
                                for dx in -BLOCK_LIGHT_RADIUS..=BLOCK_LIGHT_RADIUS {
                                    let dist = dx.abs() + dy.abs() + dz.abs();
                                    if dist == 0 || dist > BLOCK_LIGHT_RADIUS + 1 {
                                        continue;
                                    }
                                    let Some((target_pos, target_local)) =
                                        neighbor_cell(pos, [x, y, z], [dx, dy, dz])
                                    else {
                                        continue;
                                    };
                                    if !volumes.contains_key(&target_pos) {
                                        continue;
                                    }
                                    let attenuation =
                                        1.0 - (dist - 1) as f32 / (BLOCK_LIGHT_RADIUS + 1) as f32;
                                    let value = (f32::from(base) * attenuation).round() as u8;
                                    let grid = block_grids
                                        .entry(target_pos)
                                        .or_insert_with(|| vec![0_u8; MACRO_VOLUME]);
                                    let target_index = target_local[0]
                                        + MACRO_EDGE
                                            * (target_local[2] + MACRO_EDGE * target_local[1]);
                                    grid[target_index] = grid[target_index].max(value);
                                }
                            }
                        }
                    }
                }
            }
        }
        Self {
            volumes,
            chunk_lights,
            block_grids,
            column_tops,
        }
    }

    /// Computes per-quad light in mesh layer/quad order (opaque, cutout, translucent).
    pub(crate) fn quad_lights(&self, pos: MacroChunkPos, mesh: &ChunkMesh) -> Vec<FarQuadLight> {
        let mut lights =
            Vec::with_capacity(mesh.opaque.len() + mesh.cutout.len() + mesh.translucent.len());
        for quad in mesh
            .opaque
            .iter()
            .chain(&mesh.cutout)
            .chain(&mesh.translucent)
        {
            lights.push(self.quad_light(pos, *quad));
        }
        lights
    }

    fn quad_light(&self, pos: MacroChunkPos, quad: Quad) -> FarQuadLight {
        let Some((air, _face_center)) = quad_air_sample(pos, &quad) else {
            return FarQuadLight {
                sky: 255,
                block: 0,
                sun: 255,
            };
        };
        // Direct chunk-light transport: nearest-voxel sky/block nibble from the adjacent
        // air cell when that source chunk has a derived light volume.
        let transported = self.chunk_light_at(pos.lod, air);
        let sky = transported.map_or_else(|| self.fallback_sky(pos.lod, air), |l| l.0);
        let block = transported.map_or_else(|| self.fallback_block(pos.lod, air), |l| l.1);
        let sun = if self.sun_occluded(pos.lod, air) {
            0.0
        } else {
            1.0
        };
        FarQuadLight {
            sky: quantize(sky),
            block: quantize(block),
            sun: quantize(sun),
        }
    }

    fn macro_cell_at(&self, lod: u8, world_block: [i64; 3]) -> Option<(MacroChunkPos, [usize; 3])> {
        let chunk = ChunkPos {
            x: world_block[0].div_euclid(CHUNK_EDGE),
            y: world_block[1].div_euclid(CHUNK_EDGE),
            z: world_block[2].div_euclid(CHUNK_EDGE),
        };
        let pos = MacroChunkPos::from_chunk(lod, chunk)?;
        let origin = pos.block_origin()?;
        let cell = pos.cell_size();
        let mut local = [0_usize; 3];
        for axis in 0..3 {
            let delta = world_block[axis].checked_sub(origin[axis])?;
            let index = delta.div_euclid(cell);
            local[axis] = usize::try_from(index).ok()?;
            if local[axis] >= MACRO_EDGE {
                return None;
            }
        }
        Some((pos, local))
    }

    fn is_solid(&self, lod: u8, world_block: [i64; 3]) -> bool {
        let Some((pos, local)) = self.macro_cell_at(lod, world_block) else {
            return false;
        };
        self.volumes.get(&pos).is_some_and(|cells| {
            cells[local[0] + MACRO_EDGE * (local[2] + MACRO_EDGE * local[1])] != BlockStateId::AIR
        })
    }

    /// Nearest-voxel chunk light at the air cell, if the covering source chunk has light.
    fn chunk_light_at(&self, _lod: u8, air: [i64; 3]) -> Option<(f32, f32)> {
        let chunk = ChunkPos {
            x: air[0].div_euclid(CHUNK_EDGE),
            y: air[1].div_euclid(CHUNK_EDGE),
            z: air[2].div_euclid(CHUNK_EDGE),
        };
        let light = self.chunk_lights.get(&chunk)?;
        let local = [
            air[0].rem_euclid(CHUNK_EDGE) as usize,
            air[1].rem_euclid(CHUNK_EDGE) as usize,
            air[2].rem_euclid(CHUNK_EDGE) as usize,
        ];
        let index = local[0] + 32 * (local[2] + 32 * local[1]);
        let index = LocalIndex::new(u16::try_from(index).ok()?)?;
        let packed = light.packed(index);
        Some((
            f32::from(packed >> 4) / 15.0,
            f32::from(packed & 0x0f) / 15.0,
        ))
    }

    /// Coarse vertical openness when no derived chunk light exists at the air cell.
    fn fallback_sky(&self, lod: u8, air: [i64; 3]) -> f32 {
        let Some((pos, local)) = self.macro_cell_at(lod, air) else {
            return 1.0;
        };
        let column = local[0] + MACRO_EDGE * local[2];
        if let Some(tops) = self.column_tops.get(&pos)
            && u8::try_from(local[1]).unwrap_or(32) < tops[column]
        {
            return OVERHANG_SKY;
        }
        // Check up to two macro layers above in the same column for ceiling/overhang.
        let mut above = pos;
        for _ in 0..=2 {
            let Some(next) = MacroChunkPos::new(lod, above.x, above.y + 1, above.z) else {
                break;
            };
            let Some(tops) = self.column_tops.get(&next) else {
                break;
            };
            if tops[column] > 0 {
                return OVERHANG_SKY;
            }
            above = next;
        }
        1.0
    }

    /// Coarse warm block light from the precomputed emissive splat grid.
    fn fallback_block(&self, lod: u8, air: [i64; 3]) -> f32 {
        let Some((pos, local)) = self.macro_cell_at(lod, air) else {
            return 0.0;
        };
        let Some(grid) = self.block_grids.get(&pos) else {
            return 0.0;
        };
        let index = local[0] + MACRO_EDGE * (local[2] + MACRO_EDGE * local[1]);
        f32::from(grid[index]) / 255.0
    }

    /// Deterministic bounded horizon/occupancy march along the shared sun direction.
    fn sun_occluded(&self, lod: u8, air: [i64; 3]) -> bool {
        let cell = self
            .macro_cell_at(lod, air)
            .map_or(1.0, |(pos, _)| pos.cell_size() as f32)
            .max(1.0);
        // Step one coarse cell per iteration (2 blocks at LOD1, 4 at LOD2) so the march
        // stays in coarse occupancy space; reach is 32/64 blocks along the sun.
        let step = cell;
        let mut p = [
            air[0] as f32 + 0.5,
            air[1] as f32 + 0.5,
            air[2] as f32 + 0.5,
        ];
        for _ in 0..MAX_SUN_STEPS {
            p[0] += FAR_SUN_DIR[0] * step;
            p[1] += FAR_SUN_DIR[1] * step;
            p[2] += FAR_SUN_DIR[2] * step;
            let probe = [
                p[0].floor() as i64,
                p[1].floor() as i64,
                p[2].floor() as i64,
            ];
            if self.is_solid(lod, probe) {
                return true;
            }
        }
        false
    }
}

/// Maps a local macro cell index plus delta to the containing macro cell, crossing
/// same-LOD macro boundaries (bounded by `MacroChunkPos::new`).
fn neighbor_cell(
    pos: MacroChunkPos,
    local: [usize; 3],
    delta: [i32; 3],
) -> Option<(MacroChunkPos, [usize; 3])> {
    let edge = MACRO_EDGE as i32;
    let mut macro_delta = [0_i64; 3];
    let mut target = [0_usize; 3];
    for axis in 0..3 {
        let index = local[axis] as i32 + delta[axis];
        macro_delta[axis] = i64::from(index.div_euclid(edge));
        target[axis] = usize::try_from(index.rem_euclid(edge)).ok()?;
    }
    let target_pos = MacroChunkPos::new(
        pos.lod,
        pos.x.checked_add(macro_delta[0])?,
        pos.y.checked_add(macro_delta[1])?,
        pos.z.checked_add(macro_delta[2])?,
    )?;
    Some((target_pos, target))
}

/// Computes the face-plane center and adjacent air block for a macro quad sample.
fn quad_air_sample(pos: MacroChunkPos, quad: &Quad) -> Option<([i64; 3], [f32; 3])> {
    let origin = pos.block_origin()?;
    let cell = pos.cell_size() as f32;
    let (u_axis, v_axis, normal) = match quad.face {
        FaceDir::NegX => (2, 1, [-1.0, 0.0, 0.0]),
        FaceDir::PosX => (2, 1, [1.0, 0.0, 0.0]),
        FaceDir::NegY => (0, 2, [0.0, -1.0, 0.0]),
        FaceDir::PosY => (0, 2, [0.0, 1.0, 0.0]),
        FaceDir::NegZ => (0, 1, [0.0, 0.0, -1.0]),
        FaceDir::PosZ => (0, 1, [0.0, 0.0, 1.0]),
    };
    let mut center_cell = [
        f32::from(quad.origin[0]),
        f32::from(quad.origin[1]),
        f32::from(quad.origin[2]),
    ];
    center_cell[u_axis] += f32::from(quad.extent_u.get()) * 0.5;
    center_cell[v_axis] += f32::from(quad.extent_v.get()) * 0.5;
    let face_center = [
        origin[0] as f32 + center_cell[0] * cell,
        origin[1] as f32 + center_cell[1] * cell,
        origin[2] as f32 + center_cell[2] * cell,
    ];
    let air = [
        (face_center[0] + normal[0] * 0.5).floor() as i64,
        (face_center[1] + normal[1] * 0.5).floor() as i64,
        (face_center[2] + normal[2] * 0.5).floor() as i64,
    ];
    Some((air, face_center))
}

fn quantize(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Counts coarse light metrics over one macro's quad lights.
pub(crate) fn accumulate_light_metrics(metrics: &mut FarLightMetrics, lights: &[FarQuadLight]) {
    metrics.quads += lights.len();
    metrics.sun_occluded += lights.iter().filter(|light| light.sun == 0).count();
    metrics.block_lit += lights.iter().filter(|light| light.block > 0).count();
    metrics.sky_open += lights.iter().filter(|light| light.sky >= 200).count();
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU8;

    use voxy_mesher::{ChunkMesh, QuadDiagonal, RenderLayer};
    use voxy_world::{
        BlockDef, CollisionShape, MaterialId, Occlusion, RenderKind, ResourceKey, empty_macro_cells,
    };

    use super::*;

    fn registry() -> BlockRegistry {
        let def = |key: &str, render, occlusion, collision, emission| BlockDef {
            key: ResourceKey::parse(key).unwrap(),
            render,
            occlusion,
            collision,
            face_materials: [MaterialId(0); 6],
            translucent_interface_group: None,
            emission,
            blast_resistance: 0,
        };
        BlockRegistry::new(vec![
            def(
                "voxy:air",
                RenderKind::Invisible,
                Occlusion::None,
                CollisionShape::Empty,
                0,
            ),
            def(
                "voxy:stone",
                RenderKind::Opaque,
                Occlusion::FullCube,
                CollisionShape::FullCube,
                0,
            ),
            def(
                "voxy:lamp",
                RenderKind::Opaque,
                Occlusion::FullCube,
                CollisionShape::FullCube,
                15,
            ),
        ])
        .unwrap()
    }

    fn cell_index(x: usize, y: usize, z: usize) -> usize {
        x + MACRO_EDGE * (z + MACRO_EDGE * y)
    }

    fn top_face_mesh() -> ChunkMesh {
        let quad = Quad {
            origin: [5, 3, 5],
            extent_u: NonZeroU8::new(1).unwrap(),
            extent_v: NonZeroU8::new(1).unwrap(),
            face: FaceDir::PosY,
            material: MaterialId(1),
            layer: RenderLayer::Opaque,
            ao: [3; 4],
            diagonal: QuadDiagonal::Uv,
        };
        ChunkMesh {
            opaque: vec![quad].into_boxed_slice(),
            cutout: Box::new([]),
            translucent: Box::new([]),
            bounds: voxy_mesher::LocalAabb::EMPTY,
        }
    }

    #[test]
    fn encode_packs_sky_block_sun_and_valid_bit() {
        let light = FarQuadLight {
            sky: 90,
            block: 180,
            sun: 0,
        };
        assert_eq!(light.encode(), 0x0100_B45A);
        // A sampled all-zero light is still valid (bit 24 set); the no-light sentinel is
        // the raw `0` word emitted by the renderer when no light slice is supplied.
        assert_eq!(FarQuadLight::default().encode(), 1 << 24);
    }

    #[test]
    fn coarse_light_transports_emissive_block_light_and_coarse_sun_shadow() {
        let registry = registry();
        let pos = MacroChunkPos::new(1, 0, 0, 0).unwrap();
        let origin = pos.block_origin().unwrap();
        let cell = pos.cell_size();
        let mesh = top_face_mesh();
        let quad = mesh.opaque[0];
        let (air, _) = quad_air_sample(pos, &quad).unwrap();
        let sample_local = [
            ((air[0] - origin[0]).div_euclid(cell)) as i32,
            ((air[1] - origin[1]).div_euclid(cell)) as i32,
            ((air[2] - origin[2]).div_euclid(cell)) as i32,
        ];
        let mut cells = empty_macro_cells();
        let stone = registry
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        let lamp = registry
            .find(&ResourceKey::parse("voxy:lamp").unwrap())
            .unwrap();
        // Ground below the sampled air cell.
        for y in 0..sample_local[1].max(1) as usize {
            for z in 0..MACRO_EDGE {
                for x in 0..MACRO_EDGE {
                    cells[cell_index(x, y, z)] = stone;
                }
            }
        }
        // Lamp one coarse cell east of the sampled air cell (manhattan distance 1).
        let lamp_local = [sample_local[0] + 1, sample_local[1], sample_local[2]];
        if (0..MACRO_EDGE as i32).contains(&lamp_local[0]) {
            cells[cell_index(
                lamp_local[0] as usize,
                lamp_local[1] as usize,
                lamp_local[2] as usize,
            )] = lamp;
        } else {
            let mut shifted = lamp_local;
            shifted[0] = sample_local[0] - 1;
            cells[cell_index(
                shifted[0] as usize,
                shifted[1] as usize,
                shifted[2] as usize,
            )] = lamp;
        }
        // Coarse pillar on the first sun-march probe from the air cell.
        let step = cell as f32;
        let probe = [
            air[0] as f32 + 0.5 + FAR_SUN_DIR[0] * step,
            air[1] as f32 + 0.5 + FAR_SUN_DIR[1] * step,
            air[2] as f32 + 0.5 + FAR_SUN_DIR[2] * step,
        ];
        let pillar_local = [
            ((probe[0].floor() as i64 - origin[0]).div_euclid(cell)) as usize,
            ((probe[1].floor() as i64 - origin[1]).div_euclid(cell)) as usize,
            ((probe[2].floor() as i64 - origin[2]).div_euclid(cell)) as usize,
        ];
        cells[cell_index(pillar_local[0], pillar_local[1], pillar_local[2])] = stone;
        let volumes = BTreeMap::from([(pos, &cells)]);
        let chunk_lights = BTreeMap::new();
        let sampler = MacroLightSampler::new(&volumes, &chunk_lights, &registry);
        let light = sampler.quad_lights(pos, &mesh)[0];
        assert!(
            light.block > 200,
            "lamp one coarse cell away should give strong coarse block light: {light:?}"
        );
        assert_eq!(
            light.sun, 0,
            "coarse pillar on the sun ray must shadow the quad"
        );
        // Removing the pillar clears the coarse sun shadow.
        cells[cell_index(pillar_local[0], pillar_local[1], pillar_local[2])] = BlockStateId::AIR;
        let volumes = BTreeMap::from([(pos, &cells)]);
        let sampler = MacroLightSampler::new(&volumes, &chunk_lights, &registry);
        let light = sampler.quad_lights(pos, &mesh)[0];
        assert_eq!(light.sun, 255);
    }
}
