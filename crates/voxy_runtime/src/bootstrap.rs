use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use voxy_core::{CancelToken, ChunkPos, LocalPos, WorldEpoch};
use voxy_lighting::{
    LightStamp, LightVolume, LightingBudget, LightingError, LightingInput, LightingScratch,
    build_light_with_neighbor_volumes,
};
use voxy_mesher::{ChunkMesh, MeshError, MeshStamp, MeshingInput, build_mesh};
use voxy_world::{
    BlockDef, BlockRegistry, BlockStateId, ChunkData, ChunkGenerator, ChunkRevision, ChunkSnapshot,
    CollisionShape, CommitReceipt, GeneratedChunk, GenerationError, InterfaceGroupId, MaterialId,
    Occlusion, ProceduralTerrainGenerator, RegistryError, RenderKind, ResourceKey,
    SimpleTerrainGenerator, TerrainPalette, VoxelView, World, WorldLimits, WorldSeed,
};

mod parallel_derive;

/// Largest supported horizontal radius for generated startup scenes.
pub const MAX_BOOTSTRAP_RADIUS: i32 = 8;
/// Largest supported near vertical chunk-layer span (`--terrain-layers`).
///
/// One layer is 32 blocks tall; `4` layers cover blocks `0..=127`, enough for the
/// procedural terrain plus high custom generators. Windows exceeding
/// [`MAX_TERRAIN_WINDOW_CHUNKS`]/[`MAX_TERRAIN_HALO_CHUNKS`] are rejected.
///
/// **Height assumption:** terrain in near columns must fit within `32 * layers` blocks
/// (`center.y * 32 .. (center.y + layers) * 32`). Taller terrain inside the near columns
/// is neither in the near window nor drawn by the far layer (the far cutout masks the full
/// near columns across the selected macro Y range), so it becomes a gap; choose enough
/// layers for the tallest near-column terrain.
pub const MAX_TERRAIN_LAYERS: i32 = 4;
/// Maximum visible canonical chunks in one near terrain window.
pub const MAX_TERRAIN_WINDOW_CHUNKS: usize = 1024;
/// Maximum halo canonical chunks generated for one near terrain window.
pub const MAX_TERRAIN_HALO_CHUNKS: usize = 4096;

#[derive(Debug)]
pub struct BootstrapScene {
    pub anchor: ChunkPos,
    pub chunks: Vec<BootstrapChunk>,
    pub world: World,
}

/// Generates additional chunks with the same backend, seed and vegetation
/// rules used to initialize the world.
pub struct BootstrapTerrainSource {
    generator: Box<dyn ChunkGenerator>,
    seed: WorldSeed,
}

impl std::fmt::Debug for BootstrapTerrainSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BootstrapTerrainSource")
            .field("generator", &self.generator.descriptor())
            .field("seed", &self.seed)
            .finish()
    }
}

impl BootstrapTerrainSource {
    /// Generate a chunk at its absolute world position.
    ///
    /// # Errors
    /// Propagates cancellation and generation errors from the original backend.
    pub fn generate(
        &self,
        pos: ChunkPos,
        cancel: &CancelToken,
    ) -> Result<GeneratedChunk, GenerationError> {
        self.generator.generate(pos, self.seed, cancel)
    }

    /// Prepare a terrain window and its halo without changing the published world.
    ///
    /// # Errors
    /// Returns invalid radius, coordinate, snapshot, generation or derivation failures.
    pub fn prepare_window(
        &self,
        world: &World,
        retained: &BTreeMap<ChunkPos, ChunkSnapshot>,
        center: ChunkPos,
        radius: i32,
        derivation_epoch: u64,
        cancel: &CancelToken,
    ) -> Result<PreparedTerrainWindow, BootstrapError> {
        self.prepare_window_layered(world, retained, center, radius, 1, derivation_epoch, cancel)
    }

    /// Layered [`Self::prepare_window`] for a near window spanning `layers` chunk layers.
    ///
    /// # Errors
    /// Returns invalid radius/layers, generation or derivation failures.
    #[expect(
        clippy::too_many_arguments,
        reason = "layered prepare carries world, retained snapshots, placement, layers, epoch and cancellation"
    )]
    pub fn prepare_window_layered(
        &self,
        world: &World,
        retained: &BTreeMap<ChunkPos, ChunkSnapshot>,
        center: ChunkPos,
        radius: i32,
        layers: i32,
        derivation_epoch: u64,
        cancel: &CancelToken,
    ) -> Result<PreparedTerrainWindow, BootstrapError> {
        self.generate_window_layered(world, retained, center, radius, layers, cancel)?
            .derive_cancellable(world, retained, derivation_epoch, cancel)
    }

    /// Generate only chunks absent from both the world and retained snapshots.
    ///
    /// # Errors
    /// Reports invalid coordinates, radius, cancellation, or backend failures.
    pub fn generate_window(
        &self,
        world: &World,
        retained: &BTreeMap<ChunkPos, ChunkSnapshot>,
        center: ChunkPos,
        radius: i32,
        cancel: &CancelToken,
    ) -> Result<GeneratedTerrainWindow, BootstrapError> {
        self.generate_window_layered(world, retained, center, radius, 1, cancel)
    }

    /// Generates missing chunks for a near window spanning `layers` vertical chunk layers.
    ///
    /// Visible positions cover `center.y .. center.y + layers`; the halo adds one chunk
    /// below and one above (plus the horizontal halo ring). `layers = 1` matches
    /// [`Self::generate_window`].
    ///
    /// # Errors
    /// Reports invalid coordinates, radius/layers, window budget, cancellation or backend
    /// failures.
    pub fn generate_window_layered(
        &self,
        world: &World,
        retained: &BTreeMap<ChunkPos, ChunkSnapshot>,
        center: ChunkPos,
        radius: i32,
        layers: i32,
        cancel: &CancelToken,
    ) -> Result<GeneratedTerrainWindow, BootstrapError> {
        let (visible, halo) = terrain_window_positions_layered(center, radius, layers)?;
        let mut generated = BTreeMap::new();
        for &pos in &halo {
            if world.chunk(pos).is_none() && !retained.contains_key(&pos) {
                let chunk = self.generate(pos, cancel)?;
                if chunk.pos != pos {
                    return Err(GenerationError::InvalidGeneratedChunk.into());
                }
                generated.insert(pos, chunk);
            }
        }
        Ok(GeneratedTerrainWindow {
            visible,
            halo,
            generated,
        })
    }
}

pub(crate) fn terrain_window_positions(
    center: ChunkPos,
    radius: i32,
) -> Result<(Vec<ChunkPos>, BTreeSet<ChunkPos>), BootstrapError> {
    terrain_window_positions_layered(center, radius, 1)
}

/// Validates `radius`/`layers` and returns `(visible, halo)` chunk positions.
///
/// Visible chunks cover `center.y .. center.y + layers` in a `(2*radius+1)^2` square;
/// the halo covers `center.y - 1 ..= center.y + layers` in a `(2*radius+3)^2` square.
/// Window sizes are capped by [`MAX_TERRAIN_WINDOW_CHUNKS`] and
/// [`MAX_TERRAIN_HALO_CHUNKS`].
pub(crate) fn terrain_window_positions_layered(
    center: ChunkPos,
    radius: i32,
    layers: i32,
) -> Result<(Vec<ChunkPos>, BTreeSet<ChunkPos>), BootstrapError> {
    if !(0..=MAX_BOOTSTRAP_RADIUS).contains(&radius) {
        return Err(BootstrapError::InvalidRadius(radius));
    }
    if !(1..=MAX_TERRAIN_LAYERS).contains(&layers) {
        return Err(BootstrapError::InvalidLayers(layers));
    }
    let radius = i64::from(radius);
    let layers = i64::from(layers);
    let mut visible = Vec::new();
    let mut halo = std::collections::BTreeSet::new();
    for dy in -1..=layers {
        for dz in -(radius + 1)..=radius + 1 {
            for dx in -(radius + 1)..=radius + 1 {
                let pos = ChunkPos {
                    x: center
                        .x
                        .checked_add(dx)
                        .ok_or(GenerationError::CoordinateOverflow)?,
                    y: center
                        .y
                        .checked_add(dy)
                        .ok_or(GenerationError::CoordinateOverflow)?,
                    z: center
                        .z
                        .checked_add(dz)
                        .ok_or(GenerationError::CoordinateOverflow)?,
                };
                halo.insert(pos);
                if dy >= 0 && dy < layers && dx.abs() <= radius && dz.abs() <= radius {
                    visible.push(pos);
                }
            }
        }
    }
    if visible.len() > MAX_TERRAIN_WINDOW_CHUNKS || halo.len() > MAX_TERRAIN_HALO_CHUNKS {
        return Err(BootstrapError::TerrainWindowTooLarge {
            visible: visible.len(),
            halo: halo.len(),
        });
    }
    Ok((visible, halo))
}

/// Validates a near terrain window configuration without generating anything.
///
/// # Errors
/// Returns [`BootstrapError::InvalidRadius`], [`BootstrapError::InvalidLayers`] or
/// [`BootstrapError::TerrainWindowTooLarge`].
pub fn validate_terrain_window(radius: i32, layers: i32) -> Result<(), BootstrapError> {
    terrain_window_positions_layered(ChunkPos { x: 0, y: 0, z: 0 }, radius, layers).map(|_| ())
}

#[derive(Debug)]
pub struct GeneratedTerrainWindow {
    visible: Vec<ChunkPos>,
    halo: std::collections::BTreeSet<ChunkPos>,
    generated: BTreeMap<ChunkPos, GeneratedChunk>,
}

impl GeneratedTerrainWindow {
    /// Combine generated chunks with current resident data and retained edits.
    ///
    /// # Errors
    /// Rejects missing or invalid snapshots and failures during derivation.
    pub fn derive(
        &self,
        world: &World,
        retained: &BTreeMap<ChunkPos, ChunkSnapshot>,
        derivation_epoch: u64,
    ) -> Result<PreparedTerrainWindow, BootstrapError> {
        self.derive_reusing(world, retained, derivation_epoch, &BTreeMap::new())
    }

    /// Derive terrain geometry and lighting with cancellation.
    ///
    /// # Errors
    /// Rejects cancellation, invalid snapshots or failed derivation.
    pub fn derive_cancellable(
        &self,
        world: &World,
        retained: &BTreeMap<ChunkPos, ChunkSnapshot>,
        derivation_epoch: u64,
        cancel: &CancelToken,
    ) -> Result<PreparedTerrainWindow, BootstrapError> {
        self.derive_reusing_cancellable(world, retained, derivation_epoch, &BTreeMap::new(), cancel)
    }

    /// Reuse local meshes and lighting when the center and entire halo have the same revisions.
    /// `existing` must contain results from the same world and registry.
    ///
    /// # Errors
    /// Rejects missing or invalid snapshots and failures during derivation.
    pub fn derive_reusing(
        &self,
        world: &World,
        retained: &BTreeMap<ChunkPos, ChunkSnapshot>,
        derivation_epoch: u64,
        existing: &BTreeMap<ChunkPos, BootstrapChunk>,
    ) -> Result<PreparedTerrainWindow, BootstrapError> {
        self.derive_reusing_cancellable(
            world,
            retained,
            derivation_epoch,
            existing,
            &CancelToken::new(),
        )
    }

    /// Reuse matching geometry while allowing cancellation during derivation.
    ///
    /// # Errors
    /// Rejects cancellation, invalid snapshots or failed derivation.
    pub fn derive_reusing_cancellable(
        &self,
        world: &World,
        retained: &BTreeMap<ChunkPos, ChunkSnapshot>,
        derivation_epoch: u64,
        existing: &BTreeMap<ChunkPos, BootstrapChunk>,
        token: &CancelToken,
    ) -> Result<PreparedTerrainWindow, BootstrapError> {
        if token.is_cancelled() {
            return Err(GenerationError::Cancelled.into());
        }
        let evict = world
            .resident_chunk_positions()
            .filter(|pos| !self.halo.contains(pos))
            .collect::<Vec<_>>();
        let mut restore = Vec::new();
        let mut generate = Vec::new();
        for &pos in &self.halo {
            if world.chunk(pos).is_some() {
                continue;
            }
            if let Some(snapshot) = retained.get(&pos) {
                if snapshot.pos != pos {
                    return Err(BootstrapError::MissingGeneratedChunk);
                }
                restore.push(snapshot.clone());
            } else {
                generate.push(
                    self.generated
                        .get(&pos)
                        .cloned()
                        .ok_or(BootstrapError::MissingGeneratedChunk)?,
                );
            }
        }
        let mut world = world.clone();
        for &pos in &self.halo {
            if world.chunk(pos).is_none()
                && !retained.contains_key(&pos)
                && self.generated.contains_key(&pos)
            {
                world.forget_unloaded_revision(pos);
            }
        }
        let evicted = world.replace_resident_generated_chunks(&evict, &restore, generate)?;
        let registry = world.registry_handle();
        let ctx = parallel_derive::DeriveContext {
            registry: &registry,
            derivation_epoch,
            lighting_budget: LightingBudget::default(),
            token,
        };
        let multi_layer = self
            .visible
            .first()
            .is_some_and(|first| self.visible.iter().any(|pos| pos.y != first.y));
        let (chunks, reused_chunks) = if multi_layer {
            // Multi-layer near windows need top-down sky propagation and neighbor
            // `LightVolume` transfer between vertical layers; reuse is skipped so the
            // vertical solve always sees consistent neighbor light.
            let snapshots: BTreeMap<_, _> = self
                .halo
                .iter()
                .filter_map(|&pos| world.chunk(pos).map(|snapshot| (pos, snapshot)))
                .collect();
            let chunks = rebuild_vertical_controlled(
                &registry,
                &snapshots,
                &self.visible,
                derivation_epoch,
                LightingBudget::default(),
                token,
            )?;
            (chunks, 0)
        } else {
            parallel_derive::derive_window_reusing(&self.visible, existing, &world, ctx)?
        };
        Ok(PreparedTerrainWindow {
            world,
            chunks,
            reused_chunks,
            evicted,
            restored: restore.into_iter().map(|chunk| chunk.pos).collect(),
        })
    }
}

#[derive(Debug)]
pub struct PreparedTerrainWindow {
    pub world: World,
    pub chunks: Vec<BootstrapChunk>,
    pub reused_chunks: usize,
    pub evicted: Vec<ChunkSnapshot>,
    pub restored: Vec<ChunkPos>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BootstrapChunk {
    pub pos: ChunkPos,
    pub mesh: ChunkMesh,
    pub light: LightVolume,
    local_mesh_stamp: Option<MeshStamp>,
}

impl BootstrapChunk {
    /// Verify the epoch, local light dependencies and all available mesh dependencies.
    pub fn matches_world(&self, world: &World, epoch: u64) -> bool {
        parallel_derive::matches_world(self, world, epoch)
    }

    /// Label a validated snapshot with its publication epoch without changing source revisions.
    pub fn assign_derivation_epoch(&mut self, epoch: u64) {
        self.light.stamp.lighting_epoch = epoch;
        if let Some(stamp) = &mut self.local_mesh_stamp {
            stamp.mesher_epoch = epoch;
        }
    }
}

/// Builds a renderer-neutral, halo-correct square of generated chunks.
///
/// # Errors
///
/// Returns registry, generation, or meshing failures without mutating global state.
pub fn build_bootstrap_scene(seed: u64, radius: i32) -> Result<BootstrapScene, BootstrapError> {
    build_scene(seed, radius, false)
}

/// Builds natural terrain with seeded biomes and water-filled lowlands.
///
/// # Errors
/// Returns registry, generation, lighting, or meshing failures.
pub fn build_procedural_scene(seed: u64, radius: i32) -> Result<BootstrapScene, BootstrapError> {
    build_scene(seed, radius, true)
}

/// Builds the existing halo-correct scene with a caller-selected generator.
/// The factory receives IDs from the actual scene registry; accelerator crates
/// stay outside the renderer-neutral runtime dependency graph.
/// # Errors
/// Reports factory, generation, meshing and lighting errors without fallback.
pub fn build_generated_scene(
    seed: u64,
    radius: i32,
    factory: impl FnOnce(
        TerrainPalette,
        BlockStateId,
    ) -> Result<Box<dyn ChunkGenerator>, GenerationError>,
) -> Result<BootstrapScene, BootstrapError> {
    build_streamable_generated_scene(seed, radius, false, factory).map(|(scene, _)| scene)
}

/// Keeps seeded plant blocks as gameplay markers while rendering them through native meshes.
/// # Errors
/// Returns the same bounded bootstrap failures as `build_generated_scene`.
pub fn build_generated_scene_with_mesh_plants(
    seed: u64,
    radius: i32,
    factory: impl FnOnce(
        TerrainPalette,
        BlockStateId,
    ) -> Result<Box<dyn ChunkGenerator>, GenerationError>,
) -> Result<BootstrapScene, BootstrapError> {
    build_streamable_generated_scene(seed, radius, true, factory).map(|(scene, _)| scene)
}

/// Builds procedural terrain and retains its exact generator for later residency changes.
///
/// # Errors
/// Returns the same bounded failures as `build_generated_scene`.
pub fn build_streamable_generated_scene(
    seed: u64,
    radius: i32,
    mesh_plants: bool,
    factory: impl FnOnce(
        TerrainPalette,
        BlockStateId,
    ) -> Result<Box<dyn ChunkGenerator>, GenerationError>,
) -> Result<(BootstrapScene, BootstrapTerrainSource), BootstrapError> {
    build_scene_using_generator(seed, radius, 1, true, mesh_plants, factory)
}

/// Layered [`build_streamable_generated_scene`] for `layers` visible near chunk layers.
///
/// `layers = 1` is identical to [`build_streamable_generated_scene`]. With `layers > 1`
/// the startup scene derives visible chunks across `y = 0 .. layers` with vertical skylight
/// propagation and a halo spanning `y = -1 ..= layers`.
///
/// # Errors
/// Returns the same bounded failures as [`build_streamable_generated_scene`], plus
/// invalid layer counts or oversized windows.
pub fn build_streamable_generated_scene_layered(
    seed: u64,
    radius: i32,
    layers: i32,
    mesh_plants: bool,
    factory: impl FnOnce(
        TerrainPalette,
        BlockStateId,
    ) -> Result<Box<dyn ChunkGenerator>, GenerationError>,
) -> Result<(BootstrapScene, BootstrapTerrainSource), BootstrapError> {
    build_scene_using_generator(seed, radius, layers, true, mesh_plants, factory)
}

/// Builds a multi-layer vertical procedural scene across `y_min..=y_max` with halo chunks
/// `(y_min - 1)..=(y_max + 1)` and top-down + lateral cross-chunk light propagation.
///
/// # Errors
///
/// Rejects invalid radii (`!(0..=8)`), inverted or unbounded vertical spans, and generation,
/// lighting, or meshing failures.
pub fn build_vertical_procedural_scene(
    seed: u64,
    radius: i32,
    y_min: i32,
    y_max: i32,
    mesh_plants: bool,
) -> Result<BootstrapScene, BootstrapError> {
    if !(0..=MAX_BOOTSTRAP_RADIUS).contains(&radius) {
        return Err(BootstrapError::InvalidRadius(radius));
    }
    if y_min > y_max || y_max - y_min > 16 {
        return Err(BootstrapError::InvalidRadius(y_max - y_min));
    }
    let registry = Arc::new(registry_with_mesh_plants(mesh_plants)?);
    let palette = TerrainPalette {
        air: registry
            .find(&ResourceKey::parse("voxy:air")?)
            .ok_or(BootstrapError::MissingBuiltin)?,
        surface: registry
            .find(&ResourceKey::parse("voxy:grass")?)
            .ok_or(BootstrapError::MissingBuiltin)?,
        soil: registry
            .find(&ResourceKey::parse("voxy:dirt")?)
            .ok_or(BootstrapError::MissingBuiltin)?,
        stone: registry
            .find(&ResourceKey::parse("voxy:stone")?)
            .ok_or(BootstrapError::MissingBuiltin)?,
    };
    let token = CancelToken::new();
    let water = registry
        .find(&ResourceKey::parse("voxy:water_8")?)
        .ok_or(BootstrapError::MissingBuiltin)?;
    let generator = voxy_world::VegetationGenerator::new(
        Box::new(ProceduralTerrainGenerator::new(palette, water)),
        ProceduralTerrainGenerator::new(palette, water),
        voxy_world::VegetationPalette {
            air: palette.air,
            wood: registry
                .find(&ResourceKey::parse("voxy:wood")?)
                .ok_or(BootstrapError::MissingBuiltin)?,
            leaves: registry
                .find(&ResourceKey::parse("voxy:leaves")?)
                .ok_or(BootstrapError::MissingBuiltin)?,
        },
    );
    let radius_i64 = i64::from(radius);
    let y_lo = i64::from(y_min);
    let y_hi = i64::from(y_max);
    let mut snapshots = BTreeMap::new();
    for y in (y_lo - 1)..=(y_hi + 1) {
        for z in -(radius_i64 + 1)..=(radius_i64 + 1) {
            for x in -(radius_i64 + 1)..=(radius_i64 + 1) {
                let pos = ChunkPos { x, y, z };
                let generated = generator.generate(pos, WorldSeed(seed), &token)?;
                snapshots.insert(
                    pos,
                    ChunkSnapshot {
                        pos,
                        revision: ChunkRevision::default(),
                        data: Arc::new(ChunkData {
                            blocks: generated.data.blocks,
                            block_data: BTreeMap::new(),
                        }),
                    },
                );
            }
        }
    }
    let mut positions = Vec::new();
    for y in y_lo..=y_hi {
        for z in -radius_i64..=radius_i64 {
            for x in -radius_i64..=radius_i64 {
                positions.push(ChunkPos { x, y, z });
            }
        }
    }
    let chunks = rebuild_vertical_chunks_from_snapshots(&registry, &snapshots, &positions, 1)?;
    let mut world = World::new(
        WorldEpoch::new(1).ok_or(BootstrapError::InvalidWorldEpoch)?,
        registry,
        WorldLimits::default(),
    );
    for snapshot in snapshots.values() {
        world.insert_generated(GeneratedChunk {
            pos: snapshot.pos,
            data: (*snapshot.data).clone(),
        })?;
    }
    Ok(BootstrapScene {
        anchor: ChunkPos { x: 0, y: 0, z: 0 },
        chunks,
        world,
    })
}

fn build_scene(seed: u64, radius: i32, procedural: bool) -> Result<BootstrapScene, BootstrapError> {
    build_scene_using_generator(seed, radius, 1, procedural, false, |palette, water| {
        Ok(if procedural {
            Box::new(ProceduralTerrainGenerator::new(palette, water)) as Box<dyn ChunkGenerator>
        } else {
            Box::new(SimpleTerrainGenerator::new(palette, 7, 8)) as Box<dyn ChunkGenerator>
        })
    })
    .map(|(scene, _)| scene)
}

fn build_scene_using_generator(
    seed: u64,
    radius: i32,
    layers: i32,
    procedural: bool,
    mesh_plants: bool,
    factory: impl FnOnce(
        TerrainPalette,
        BlockStateId,
    ) -> Result<Box<dyn ChunkGenerator>, GenerationError>,
) -> Result<(BootstrapScene, BootstrapTerrainSource), BootstrapError> {
    if !(0..=MAX_BOOTSTRAP_RADIUS).contains(&radius) {
        return Err(BootstrapError::InvalidRadius(radius));
    }
    let (visible_positions, halo_positions) =
        terrain_window_positions_layered(ChunkPos { x: 0, y: 0, z: 0 }, radius, layers)?;
    let registry = Arc::new(registry_with_mesh_plants(mesh_plants)?);
    let palette = TerrainPalette {
        air: registry
            .find(&ResourceKey::parse("voxy:air")?)
            .ok_or(BootstrapError::MissingBuiltin)?,
        surface: registry
            .find(&ResourceKey::parse("voxy:grass")?)
            .ok_or(BootstrapError::MissingBuiltin)?,
        soil: registry
            .find(&ResourceKey::parse("voxy:dirt")?)
            .ok_or(BootstrapError::MissingBuiltin)?,
        stone: registry
            .find(&ResourceKey::parse("voxy:stone")?)
            .ok_or(BootstrapError::MissingBuiltin)?,
    };
    let token = CancelToken::new();
    let water = registry
        .find(&ResourceKey::parse("voxy:water_8")?)
        .ok_or(BootstrapError::MissingBuiltin)?;
    let base = factory(palette, water)?;
    let generator: Box<dyn ChunkGenerator> = if procedural {
        Box::new(voxy_world::VegetationGenerator::new(
            base,
            ProceduralTerrainGenerator::new(palette, water),
            voxy_world::VegetationPalette {
                air: palette.air,
                wood: registry
                    .find(&ResourceKey::parse("voxy:wood")?)
                    .ok_or(BootstrapError::MissingBuiltin)?,
                leaves: registry
                    .find(&ResourceKey::parse("voxy:leaves")?)
                    .ok_or(BootstrapError::MissingBuiltin)?,
            },
        ))
    } else {
        base
    };
    let source = BootstrapTerrainSource {
        generator,
        seed: WorldSeed(seed),
    };
    let grass = registry
        .find(&ResourceKey::parse("voxy:grass")?)
        .ok_or(BootstrapError::MissingBuiltin)?;
    let dirt = registry
        .find(&ResourceKey::parse("voxy:dirt")?)
        .ok_or(BootstrapError::MissingBuiltin)?;
    let mut snapshots = BTreeMap::new();
    for &pos in &halo_positions {
        let mut generated = source.generate(pos, &token)?;
        if !procedural && pos == ChunkPos::default() {
            let mut updates = Vec::new();
            for x in 12..=20 {
                for z in 12..=20 {
                    updates.push((LocalPos::new(x, 18, z)?.index(), water));
                }
            }
            for (tree_x, tree_z) in [(5, 5), (26, 6), (6, 26), (26, 26)] {
                add_lcd_tree(&mut updates, tree_x, tree_z, dirt, grass)?;
            }
            generated.data.blocks = generated.data.blocks.with_updates(&updates)?;
        }
        snapshots.insert(
            pos,
            ChunkSnapshot {
                pos,
                revision: ChunkRevision::default(),
                data: Arc::new(generated.data),
            },
        );
    }
    let chunks = if layers > 1 {
        rebuild_vertical_chunks_from_snapshots(&registry, &snapshots, &visible_positions, 1)?
    } else {
        rebuild_chunks_from_snapshots(&registry, &snapshots, &visible_positions, 1)?
    };
    let mut world = World::new(
        WorldEpoch::new(1).ok_or(BootstrapError::InvalidWorldEpoch)?,
        registry,
        WorldLimits::default(),
    );
    for snapshot in snapshots.values() {
        world.insert_generated(GeneratedChunk {
            pos: snapshot.pos,
            data: (*snapshot.data).clone(),
        })?;
    }
    Ok((
        BootstrapScene {
            anchor: ChunkPos { x: 0, y: 0, z: 0 },
            chunks,
            world,
        },
        source,
    ))
}

fn add_lcd_tree(
    updates: &mut Vec<(voxy_core::LocalIndex, voxy_world::BlockStateId)>,
    x: u8,
    z: u8,
    trunk: voxy_world::BlockStateId,
    leaves: voxy_world::BlockStateId,
) -> Result<(), voxy_core::InvalidLocalPos> {
    for y in 8..=11 {
        updates.push((LocalPos::new(x, y, z)?.index(), trunk));
    }
    for y in 11..=13 {
        let radius = if y == 13 { 1_i16 } else { 2_i16 };
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() + dz.abs() > radius + 1 || (dx == 0 && dz == 0 && y == 11) {
                    continue;
                }
                let leaf_x = u8::try_from(i16::from(x) + dx).expect("tree stays inside chunk");
                let leaf_z = u8::try_from(i16::from(z) + dz).expect("tree stays inside chunk");
                updates.push((LocalPos::new(leaf_x, y, leaf_z)?.index(), leaves));
            }
        }
    }
    Ok(())
}

/// Builds the central chunk for callers that only need a single mesh.
///
/// # Errors
///
/// Returns registry, generation, or meshing failures.
pub fn build_bootstrap_mesh(seed: u64) -> Result<ChunkMesh, BootstrapError> {
    build_bootstrap_scene(seed, 0)?
        .chunks
        .pop()
        .map(|chunk| chunk.mesh)
        .ok_or(BootstrapError::MissingGeneratedChunk)
}

/// Rebuilds renderer-derived light and mesh data from current canonical snapshots.
///
/// # Errors
///
/// Returns missing chunks, lighting or meshing failures without mutating canonical state.
pub fn rebuild_bootstrap_chunks(
    world: &World,
    positions: &[ChunkPos],
    derivation_epoch: u64,
) -> Result<Vec<BootstrapChunk>, BootstrapError> {
    let registry = world.registry_handle();
    let token = CancelToken::new();
    let ctx = parallel_derive::DeriveContext {
        registry: &registry,
        derivation_epoch,
        lighting_budget: LightingBudget::default(),
        token: &token,
    };
    parallel_derive::derive_positions_parallel(positions, ctx, |neighbor| world.chunk(neighbor))
}

/// Extracts only `positions` and their 26-neighbor halos (`Arc`-cheap `ChunkSnapshot` clones)
/// from `world` without cloning the full `World` `BTreeMap`.
#[must_use]
pub fn extract_chunk_neighborhood(
    world: &World,
    positions: &[ChunkPos],
) -> BTreeMap<ChunkPos, ChunkSnapshot> {
    let mut snapshots = BTreeMap::new();
    for &pos in positions {
        for dz in -1..=1_i64 {
            for dy in -1..=1_i64 {
                for dx in -1..=1_i64 {
                    let (Some(x), Some(y), Some(z)) = (
                        pos.x.checked_add(dx),
                        pos.y.checked_add(dy),
                        pos.z.checked_add(dz),
                    ) else {
                        continue;
                    };
                    let target = ChunkPos { x, y, z };
                    if let std::collections::btree_map::Entry::Vacant(entry) =
                        snapshots.entry(target)
                        && let Some(snapshot) = world.chunk(target)
                    {
                        entry.insert(snapshot);
                    }
                }
            }
        }
    }
    snapshots
}

/// Rebuilds renderer-derived light and mesh data from an extracted neighborhood snapshot map.
///
/// # Errors
///
/// Returns missing chunks, lighting or meshing failures without mutating canonical state.
pub fn rebuild_chunks_from_snapshots(
    registry: &Arc<BlockRegistry>,
    snapshots: &BTreeMap<ChunkPos, ChunkSnapshot>,
    positions: &[ChunkPos],
    derivation_epoch: u64,
) -> Result<Vec<BootstrapChunk>, BootstrapError> {
    rebuild_local_controlled(
        registry,
        snapshots,
        positions,
        derivation_epoch,
        LightingBudget::default(),
        &CancelToken::new(),
    )
}

pub(crate) fn rebuild_local_controlled(
    registry: &Arc<BlockRegistry>,
    snapshots: &BTreeMap<ChunkPos, ChunkSnapshot>,
    positions: &[ChunkPos],
    derivation_epoch: u64,
    lighting_budget: LightingBudget,
    token: &CancelToken,
) -> Result<Vec<BootstrapChunk>, BootstrapError> {
    let ctx = parallel_derive::DeriveContext {
        registry,
        derivation_epoch,
        lighting_budget,
        token,
    };
    parallel_derive::derive_positions_parallel(positions, ctx, |neighbor| {
        snapshots.get(&neighbor).cloned()
    })
}

/// Rebuilds a multi-layer vertical column/grid of chunks with top-down sky propagation
/// and cross-seam neighbor `LightVolume` transfer (`build_light_with_neighbor_volumes`).
///
/// # Exact lighting context
///
/// `positions` is treated as the complete resident vertical set for sky seeding: a chunk
/// whose `PosY` neighbor is absent from `positions` receives direct sky from above
/// (subject only to the immediate upper halo snapshot). Passing a dirty subset under
/// resident layers above can therefore sky-light occluded overhangs/caves in those layers.
/// For incremental layered rebuilds pass the complete visible layered window (see
/// [`incremental_rebuild_positions`]); the default single-layer window keeps its
/// dirty-only local/vertical behavior.
///
/// # Errors
///
/// Returns missing chunks, lighting or meshing failures.
pub fn rebuild_vertical_chunks_from_snapshots(
    registry: &Arc<BlockRegistry>,
    snapshots: &BTreeMap<ChunkPos, ChunkSnapshot>,
    positions: &[ChunkPos],
    derivation_epoch: u64,
) -> Result<Vec<BootstrapChunk>, BootstrapError> {
    rebuild_vertical_controlled(
        registry,
        snapshots,
        positions,
        derivation_epoch,
        LightingBudget::default(),
        &CancelToken::new(),
    )
}

pub(crate) fn rebuild_vertical_controlled(
    registry: &Arc<BlockRegistry>,
    snapshots: &BTreeMap<ChunkPos, ChunkSnapshot>,
    positions: &[ChunkPos],
    derivation_epoch: u64,
    lighting_budget: LightingBudget,
    token: &CancelToken,
) -> Result<Vec<BootstrapChunk>, BootstrapError> {
    if token.is_cancelled() {
        return Err(GenerationError::Cancelled.into());
    }
    let mut sorted_top_down: Vec<ChunkPos> = positions.to_vec();
    sorted_top_down.sort_by(|a, b| {
        b.y.cmp(&a.y)
            .then_with(|| a.z.cmp(&b.z))
            .then_with(|| a.x.cmp(&b.x))
    });
    sorted_top_down.dedup();
    let resident_set: BTreeSet<ChunkPos> = sorted_top_down.iter().copied().collect();
    let mut light_scratch = LightingScratch::new();
    let mut solved_lights: BTreeMap<ChunkPos, LightVolume> = BTreeMap::new();

    // Pass 1 (top-down): propagate vertical skylight from highest resident `y` downward,
    // and Pass 2 (lateral): exchange skylight/blocklight across horizontal chunk seams.
    for _pass in 0..2 {
        for &pos in &sorted_top_down {
            let center = snapshots
                .get(&pos)
                .cloned()
                .ok_or(BootstrapError::MissingGeneratedChunk)?;
            let face_positions: [Option<ChunkPos>; 6] = [
                pos.x.checked_sub(1).map(|x| ChunkPos { x, ..pos }),
                pos.x.checked_add(1).map(|x| ChunkPos { x, ..pos }),
                pos.y.checked_sub(1).map(|y| ChunkPos { y, ..pos }),
                pos.y.checked_add(1).map(|y| ChunkPos { y, ..pos }),
                pos.z.checked_sub(1).map(|z| ChunkPos { z, ..pos }),
                pos.z.checked_add(1).map(|z| ChunkPos { z, ..pos }),
            ];
            let light_neighbors =
                face_positions.map(|neighbor| neighbor.and_then(|n| snapshots.get(&n).cloned()));
            let light_faces = light_neighbors
                .each_ref()
                .map(|s| s.as_ref().map(|snap| snap.revision));
            let neighbor_lights: [Option<&LightVolume>; 6] =
                face_positions.map(|neighbor| neighbor.and_then(|n| solved_lights.get(&n)));
            let sky_from_above = pos
                .y
                .checked_add(1)
                .is_none_or(|y| !resident_set.contains(&ChunkPos { y, ..pos }));
            let volume = build_light_with_neighbor_volumes(
                &LightingInput {
                    center,
                    neighbors: light_neighbors,
                    registry: Arc::clone(registry),
                    sky_from_above,
                    stamp: LightStamp {
                        center: snapshots[&pos].revision,
                        faces: light_faces,
                        registry_epoch: 1,
                        lighting_epoch: derivation_epoch,
                    },
                },
                &neighbor_lights,
                lighting_budget,
                token,
                &mut light_scratch,
            )?;
            solved_lights.insert(pos, volume);
        }
    }

    let mut chunks = Vec::with_capacity(sorted_top_down.len());
    for pos in sorted_top_down {
        let center = snapshots
            .get(&pos)
            .cloned()
            .ok_or(BootstrapError::MissingGeneratedChunk)?;
        let neighbors = parallel_derive::halo_snapshots(pos, &|p| snapshots.get(&p).cloned());
        let stamp =
            parallel_derive::mesh_stamp_from_halo(center.revision, &neighbors, derivation_epoch);
        let mesh = build_mesh(
            &MeshingInput {
                center,
                neighbors,
                registry: Arc::clone(registry),
                stamp,
            },
            token,
        )
        .map_err(BootstrapError::Mesh)?;
        let light = solved_lights
            .remove(&pos)
            .ok_or(BootstrapError::MissingGeneratedChunk)?;
        chunks.push(BootstrapChunk {
            pos,
            mesh,
            light,
            local_mesh_stamp: None,
        });
    }
    chunks.sort_by_key(|chunk| chunk.pos);
    Ok(chunks)
}

/// Chunks whose derived light or mesh can differ after `receipt` was committed.
///
/// Lighting samples a one-cell halo across all six faces, so every face neighbor of an
/// edited chunk is included; meshing only crosses a boundary at edited boundary cells,
/// which the receipt already lists per chunk. Intersect the result with the resident set,
/// pass it to [`rebuild_bootstrap_chunks`] and merge the output into the previous derived
/// chunks: the merged set equals a full rebuild of every resident chunk.
#[must_use]
pub fn invalidated_derived_chunks(receipt: &CommitReceipt) -> BTreeSet<ChunkPos> {
    let mut dirty = BTreeSet::new();
    for delta in &receipt.chunks {
        dirty.insert(delta.pos);
        dirty.extend(delta.invalidated_neighbor_meshes.iter().copied());
        for (dx, dy, dz) in [
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            if let (Some(x), Some(y), Some(z)) = (
                delta.pos.x.checked_add(dx),
                delta.pos.y.checked_add(dy),
                delta.pos.z.checked_add(dz),
            ) {
                dirty.insert(ChunkPos { x, y, z });
            }
        }
    }
    dirty
}

/// Chooses the chunk positions for one incremental derived-data rebuild batch.
///
/// - **Default single-layer window** (`resident_positions` all share one `y`): returns only
///   the dirty visible chunks, preserving the historical dirty-only local rebuild.
/// - **Layered window** (resident chunks span more than one `y` layer): returns the
///   complete visible layered window so vertical skylight propagation sees every resident
///   layer above and below the edit. This keeps overhangs/caves in layers above the dirty
///   set exactly equal to a full layered derivation; a dirty subset would wrongly seed
///   direct sky under an overhang whose chunk was not included.
///
/// Returns an empty vector when no dirty chunk is visible (for example an edit only in a
/// halo chunk); the caller can skip the rebuild batch in that case.
#[must_use]
pub fn incremental_rebuild_positions(
    resident_positions: &[ChunkPos],
    dirty_positions: &BTreeSet<ChunkPos>,
) -> Vec<ChunkPos> {
    let dirty_visible: Vec<ChunkPos> = resident_positions
        .iter()
        .copied()
        .filter(|pos| dirty_positions.contains(pos))
        .collect();
    if dirty_visible.is_empty() {
        return Vec::new();
    }
    let first_y = resident_positions.first().map(|pos| pos.y);
    let layered = resident_positions.iter().any(|pos| Some(pos.y) != first_y);
    if layered {
        resident_positions.to_vec()
    } else {
        dirty_visible
    }
}

fn registry_with_mesh_plants(mesh_plants: bool) -> Result<BlockRegistry, RegistryError> {
    let mut definitions = vec![
        definition(
            "air",
            RenderKind::Invisible,
            Occlusion::None,
            CollisionShape::Empty,
            0,
        )?,
        definition(
            "stone",
            RenderKind::Opaque,
            Occlusion::FullCube,
            CollisionShape::FullCube,
            1,
        )?,
        definition(
            "grass",
            RenderKind::Opaque,
            Occlusion::FullCube,
            CollisionShape::FullCube,
            2,
        )?,
        definition(
            "dirt",
            RenderKind::Opaque,
            Occlusion::FullCube,
            CollisionShape::FullCube,
            3,
        )?,
    ];
    for level in 1..=8 {
        definitions.push(BlockDef {
            key: ResourceKey::parse(format!("voxy:water_{level}"))?,
            render: RenderKind::Translucent,
            occlusion: Occlusion::None,
            collision: CollisionShape::Empty,
            face_materials: [MaterialId(4); 6],
            translucent_interface_group: Some(InterfaceGroupId(1)),
            emission: 0,
            blast_resistance: 0,
        });
    }
    definitions.push(definition(
        "wood",
        if mesh_plants {
            RenderKind::Invisible
        } else {
            RenderKind::Opaque
        },
        if mesh_plants {
            Occlusion::None
        } else {
            Occlusion::FullCube
        },
        CollisionShape::FullCube,
        3,
    )?);
    definitions.push(definition(
        "leaves",
        if mesh_plants {
            RenderKind::Invisible
        } else {
            RenderKind::Opaque
        },
        if mesh_plants {
            Occlusion::None
        } else {
            Occlusion::FullCube
        },
        CollisionShape::Empty,
        2,
    )?);
    BlockRegistry::new(definitions)
}

fn definition(
    name: &str,
    render: RenderKind,
    occlusion: Occlusion,
    collision: CollisionShape,
    material: u16,
) -> Result<BlockDef, RegistryError> {
    Ok(BlockDef {
        key: ResourceKey::parse(format!("voxy:{name}"))?,
        render,
        occlusion,
        collision,
        face_materials: [MaterialId(material); 6],
        translucent_interface_group: None,
        emission: 0,
        blast_resistance: if name == "air" { 0 } else { 20 },
    })
}

#[derive(Debug, thiserror::Error)]
#[error("bootstrap scene failed: {self:?}")]
pub enum BootstrapError {
    Registry(RegistryError),
    Generation(GenerationError),
    Mesh(MeshError),
    Lighting(LightingError),
    MissingBuiltin,
    MissingGeneratedChunk,
    InvalidRadius(i32),
    InvalidLayers(i32),
    TerrainWindowTooLarge { visible: usize, halo: usize },
    InvalidWorldEpoch,
    World(voxy_world::CommitError),
    Chunk(voxy_world::ChunkError),
    Local(voxy_core::InvalidLocalPos),
}

impl BootstrapError {
    pub fn is_cancelled(&self) -> bool {
        matches!(
            self,
            Self::Generation(GenerationError::Cancelled)
                | Self::Mesh(MeshError::Cancelled)
                | Self::Lighting(LightingError::Cancelled)
        )
    }
    pub fn is_lighting_budget_exceeded(&self) -> bool {
        matches!(self, Self::Lighting(LightingError::BudgetExceeded))
    }
}

impl From<RegistryError> for BootstrapError {
    fn from(error: RegistryError) -> Self {
        Self::Registry(error)
    }
}

impl From<GenerationError> for BootstrapError {
    fn from(error: GenerationError) -> Self {
        Self::Generation(error)
    }
}

impl From<LightingError> for BootstrapError {
    fn from(error: LightingError) -> Self {
        Self::Lighting(error)
    }
}

impl From<voxy_world::CommitError> for BootstrapError {
    fn from(error: voxy_world::CommitError) -> Self {
        Self::World(error)
    }
}

impl From<voxy_world::ChunkError> for BootstrapError {
    fn from(error: voxy_world::ChunkError) -> Self {
        Self::Chunk(error)
    }
}

impl From<voxy_core::InvalidLocalPos> for BootstrapError {
    fn from(error: voxy_core::InvalidLocalPos) -> Self {
        Self::Local(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_core::CHUNK_VOLUME;
    use voxy_world::{GeneratorDescriptor, PalettedBlocks};

    #[test]
    fn window_rejects_stale_light_inputs_even_with_a_matching_mesh_stamp() {
        let (scene, source) = build_streamable_generated_scene(19, 1, false, |palette, water| {
            Ok(Box::new(ProceduralTerrainGenerator::new(palette, water)))
        })
        .unwrap();
        let mut cached: BTreeMap<_, _> = scene.chunks.into_iter().map(|c| (c.pos, c)).collect();
        let retained = BTreeMap::new();
        let generated = source
            .generate_window(
                &scene.world,
                &retained,
                scene.anchor,
                1,
                &CancelToken::new(),
            )
            .unwrap();
        let baseline = generated
            .derive_reusing(&scene.world, &retained, 4, &cached)
            .unwrap();
        assert_eq!(baseline.reused_chunks, 9);
        for (i, chunk) in cached.values_mut().enumerate() {
            let light = &mut chunk.light.stamp;
            match i {
                0..=5 => light.faces[i] = None,
                6 => light.registry_epoch += 1,
                7 => light.lighting_epoch += 1,
                _ => (),
            }
        }
        let repaired = generated
            .derive_reusing(&scene.world, &retained, 4, &cached)
            .unwrap();
        assert_eq!(repaired.reused_chunks, 1);
        assert_eq!(repaired.chunks, baseline.chunks);
    }

    #[test]
    fn shifted_window_reuses_only_unchanged_halos() {
        let (mut scene, source) =
            build_streamable_generated_scene(19, 1, true, |palette, water| {
                Ok(Box::new(ProceduralTerrainGenerator::new(palette, water)))
            })
            .unwrap();
        let existing = scene
            .chunks
            .into_iter()
            .map(|chunk| (chunk.pos, chunk))
            .collect();
        let center = ChunkPos {
            x: 1,
            ..scene.anchor
        };
        let retained = BTreeMap::new();
        let cancel = CancelToken::new();
        let shifted = |world: &World| {
            source
                .generate_window(world, &retained, center, 1, &cancel)
                .unwrap()
                .derive_reusing(world, &retained, 2, &existing)
                .unwrap()
        };
        let unchanged = shifted(&scene.world);
        assert_eq!(unchanged.reused_chunks, 6);
        let stone = scene
            .world
            .registry()
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        scene
            .world
            .commit(voxy_world::EditTxn {
                source: voxy_world::EditSource::Editor,
                expected: vec![],
                writes: vec![voxy_world::VoxelWrite {
                    pos: voxy_core::VoxelPos { x: 0, y: 31, z: 0 },
                    block: stone,
                }],
            })
            .unwrap();
        let edited = shifted(&scene.world);
        assert!(edited.reused_chunks < unchanged.reused_chunks);
        let cold = source
            .prepare_window(&scene.world, &retained, center, 1, 2, &cancel)
            .unwrap();
        assert_eq!(edited.chunks, cold.chunks);
    }

    #[test]
    fn retained_terrain_source_reproduces_bootstrap_chunks() {
        let (mut scene, source) =
            build_streamable_generated_scene(19, 0, true, |palette, water| {
                Ok(Box::new(ProceduralTerrainGenerator::new(palette, water)))
            })
            .unwrap();
        let cancel = CancelToken::new();
        for pos in [
            scene.anchor,
            ChunkPos {
                x: -1,
                ..scene.anchor
            },
        ] {
            let generated = source.generate(pos, &cancel).unwrap();
            assert_eq!(generated.pos, pos);
            assert_eq!(
                generated.data.blocks,
                scene.world.chunk(pos).unwrap().data.blocks
            );
        }
        let center = ChunkPos {
            x: 3,
            ..scene.anchor
        };
        let generated = source
            .generate_window(&scene.world, &BTreeMap::new(), center, 0, &cancel)
            .unwrap();
        let stone = scene
            .world
            .registry()
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        scene
            .world
            .commit(voxy_world::EditTxn {
                source: voxy_world::EditSource::Editor,
                expected: vec![],
                writes: vec![voxy_world::VoxelWrite {
                    pos: voxy_core::VoxelPos { x: 0, y: 31, z: 0 },
                    block: stone,
                }],
            })
            .unwrap();
        let cancelled = CancelToken::new();
        cancelled.cancel();
        assert!(matches!(
            generated.derive_cancellable(&scene.world, &BTreeMap::new(), 2, &cancelled),
            Err(BootstrapError::Generation(GenerationError::Cancelled))
        ));
        let shifted = generated.derive(&scene.world, &BTreeMap::new(), 2).unwrap();
        assert_eq!(shifted.world.resident_chunk_positions().count(), 27);
        assert_eq!(shifted.chunks[0].pos, center);
        assert!(shifted.world.chunk(scene.anchor).is_none());
        let original = scene.world.chunk(scene.anchor).unwrap();
        let archive = crate::TerrainArchive::new().unwrap();
        // A chunk that was never archived is simply absent: a missing entry must
        // not abort the whole window load (see `TerrainArchive::load_window`).
        assert!(
            archive
                .load_window(&shifted.world, scene.anchor, 0)
                .unwrap()
                .is_empty()
        );
        archive
            .save_evictions(&shifted.world, &shifted.evicted)
            .unwrap();
        let retained = archive
            .load_window(&shifted.world, scene.anchor, 0)
            .unwrap();
        assert_eq!(retained.len(), 1);
        let returned = source
            .prepare_window(&shifted.world, &retained, scene.anchor, 0, 3, &cancel)
            .unwrap();
        let restored = returned.world.chunk(scene.anchor).unwrap();
        assert_eq!(restored.data.blocks, original.data.blocks);
        assert!(restored.revision > original.revision);
        assert!(returned.restored.contains(&scene.anchor));
    }

    #[test]
    fn bootstrap_scene_is_deterministic_and_nonempty() {
        let first = build_bootstrap_mesh(0x56_4f_58_59).unwrap();
        let second = build_bootstrap_mesh(0x56_4f_58_59).unwrap();
        assert_eq!(first, second);
        assert!(first.quad_count() > 6);
        assert!(!first.opaque.is_empty());
        assert!(first.cutout.is_empty());
        assert!(!first.translucent.is_empty());
    }

    #[test]
    fn multi_chunk_scene_is_sorted_halo_correct_and_deterministic() {
        let first = build_bootstrap_scene(0x56_4f_58_59, 1).unwrap();
        let second = build_bootstrap_scene(0x56_4f_58_59, 1).unwrap();
        assert_eq!(first.anchor, second.anchor);
        assert_eq!(first.chunks, second.chunks);
        assert_eq!(first.chunks.len(), 9);
        assert!(
            first
                .chunks
                .windows(2)
                .all(|pair| pair[0].pos < pair[1].pos)
        );
        assert!(first.chunks.iter().all(|chunk| chunk.mesh.quad_count() > 0));
        assert!(
            first
                .chunks
                .iter()
                .all(|chunk| chunk.light.bytes().len() == voxy_core::CHUNK_VOLUME)
        );
    }

    #[test]
    fn procedural_scene_is_deterministic_and_meshes_natural_water() {
        let first = build_procedural_scene(0x56_4f_58_59, 1).unwrap();
        let second = build_procedural_scene(0x56_4f_58_59, 1).unwrap();
        assert_eq!(first.chunks, second.chunks);
        assert_eq!(first.chunks.len(), 9);
        for name in ["voxy:wood", "voxy:leaves"] {
            let block = first
                .world
                .registry()
                .find(&ResourceKey::parse(name).unwrap())
                .unwrap();
            assert!(
                first.chunks.iter().any(|chunk| {
                    let snapshot = first.world.chunk(chunk.pos).unwrap();
                    (0..32).any(|x| {
                        (0..32).any(|z| {
                            (0..32).any(|y| {
                                snapshot
                                    .data
                                    .blocks
                                    .get(LocalPos::new(x, y, z).unwrap().index())
                                    == block
                            })
                        })
                    })
                }),
                "startup scene is missing {name}"
            );
        }
        assert!(
            first
                .chunks
                .iter()
                .any(|chunk| !chunk.mesh.translucent.is_empty())
        );
        assert!(
            first
                .chunks
                .iter()
                .all(|chunk| !chunk.mesh.opaque.is_empty())
        );
    }

    #[test]
    fn mesh_plants_keep_authoritative_blocks_without_duplicate_voxel_surfaces() {
        let block = build_procedural_scene(0x56_4f_58_59, 1).unwrap();
        let mesh = build_generated_scene_with_mesh_plants(0x56_4f_58_59, 1, |p, w| {
            Ok(Box::new(ProceduralTerrainGenerator::new(p, w)))
        })
        .unwrap();
        let wood = mesh
            .world
            .registry()
            .find(&ResourceKey::parse("voxy:wood").unwrap())
            .unwrap();
        let leaves = mesh
            .world
            .registry()
            .find(&ResourceKey::parse("voxy:leaves").unwrap())
            .unwrap();
        assert_eq!(
            mesh.world.registry().get(wood).unwrap().render,
            RenderKind::Invisible
        );
        assert_eq!(
            mesh.world.registry().get(wood).unwrap().collision,
            CollisionShape::FullCube
        );
        assert_eq!(
            mesh.world.registry().get(wood).unwrap().occlusion,
            Occlusion::None
        );
        assert_eq!(
            mesh.world.registry().get(leaves).unwrap().collision,
            CollisionShape::Empty
        );
        for chunk in &mesh.chunks {
            assert_eq!(
                mesh.world.chunk(chunk.pos).unwrap().data,
                block.world.chunk(chunk.pos).unwrap().data
            );
        }
        assert!(
            mesh.chunks
                .iter()
                .map(|c| c.mesh.quad_count())
                .sum::<usize>()
                < block
                    .chunks
                    .iter()
                    .map(|c| c.mesh.quad_count())
                    .sum::<usize>()
        );
    }

    #[test]
    fn rejects_unbounded_bootstrap_radius() {
        assert!(matches!(
            build_bootstrap_scene(1, 9),
            Err(BootstrapError::InvalidRadius(9))
        ));
    }

    #[test]
    fn invalidated_chunks_rebuild_equals_full_rebuild() {
        use voxy_core::VoxelPos;
        use voxy_world::{EditSource, EditTxn, VoxelWrite};

        let scene = build_procedural_scene(7, 1).unwrap();
        let mut world = scene.world;
        let positions: Vec<ChunkPos> = scene.chunks.iter().map(|chunk| chunk.pos).collect();
        let mut derived: BTreeMap<ChunkPos, BootstrapChunk> = scene
            .chunks
            .into_iter()
            .map(|chunk| (chunk.pos, chunk))
            .collect();
        let stone = world
            .registry()
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        let edits: Vec<Vec<VoxelPos>> = vec![
            vec![VoxelPos {
                x: 16,
                y: 16,
                z: 16,
            }],
            vec![VoxelPos { x: 0, y: 5, z: 10 }],
            vec![VoxelPos {
                x: 31,
                y: 31,
                z: 31,
            }],
            vec![
                VoxelPos { x: -1, y: 3, z: 0 },
                VoxelPos { x: 0, y: 3, z: 0 },
            ],
            (0..40)
                .map(|i| VoxelPos {
                    x: 10 + i % 20,
                    y: 12,
                    z: 31 + i / 20,
                })
                .collect(),
            vec![VoxelPos {
                x: -32,
                y: 0,
                z: -32,
            }],
        ];
        for (round, edit) in edits.iter().enumerate() {
            let block = if round % 2 == 0 {
                stone
            } else {
                BlockStateId::AIR
            };
            let receipt = world
                .commit(EditTxn {
                    source: EditSource::Simulation,
                    expected: Vec::new(),
                    writes: edit.iter().map(|&pos| VoxelWrite { pos, block }).collect(),
                })
                .unwrap();
            let dirty: Vec<ChunkPos> = invalidated_derived_chunks(&receipt)
                .into_iter()
                .filter(|pos| positions.contains(pos))
                .collect();
            assert!(!dirty.is_empty(), "round {round}");
            assert!(dirty.len() < positions.len(), "round {round}");
            for chunk in rebuild_bootstrap_chunks(&world, &dirty, 2).unwrap() {
                derived.insert(chunk.pos, chunk);
            }
            for chunk in rebuild_bootstrap_chunks(&world, &positions, 2).unwrap() {
                let cached = &derived[&chunk.pos];
                assert_eq!(cached.mesh, chunk.mesh, "round {round} {:?}", chunk.pos);
                assert_eq!(
                    cached.light.bytes(),
                    chunk.light.bytes(),
                    "round {round} {:?}",
                    chunk.pos
                );
            }
        }
    }

    #[test]
    fn layered_window_positions_extend_y_and_enforce_window_caps() {
        let center = ChunkPos { x: 2, y: 3, z: -1 };
        let (single_visible, single_halo) = terrain_window_positions(center, 1).unwrap();
        let (layered_one_visible, layered_one_halo) =
            terrain_window_positions_layered(center, 1, 1).unwrap();
        assert_eq!(single_visible, layered_one_visible);
        assert_eq!(single_halo, layered_one_halo);

        let (visible, halo) = terrain_window_positions_layered(center, 1, 3).unwrap();
        assert_eq!(visible.len(), 27);
        assert_eq!(halo.len(), 25 * 5);
        assert!(visible.iter().all(|pos| {
            (3..6).contains(&pos.y) && pos.x.abs_diff(2) <= 1 && pos.z.abs_diff(-1) <= 1
        }));
        assert!(halo.iter().any(|pos| pos.y == 2));
        assert!(halo.iter().any(|pos| pos.y == 6));
        assert!(!halo.iter().any(|pos| pos.y == 7));

        assert!(matches!(
            terrain_window_positions_layered(center, 1, 0),
            Err(BootstrapError::InvalidLayers(0))
        ));
        assert!(matches!(
            terrain_window_positions_layered(center, 1, MAX_TERRAIN_LAYERS + 1),
            Err(BootstrapError::InvalidLayers(5))
        ));
        assert!(matches!(
            terrain_window_positions_layered(center, MAX_BOOTSTRAP_RADIUS + 1, 1),
            Err(BootstrapError::InvalidRadius(9))
        ));
        assert!(matches!(
            validate_terrain_window(8, 4),
            Err(BootstrapError::TerrainWindowTooLarge {
                visible: 1156,
                halo: 2166,
            })
        ));
        assert!(validate_terrain_window(8, 3).is_ok());
        assert!(matches!(
            validate_terrain_window(1, 5),
            Err(BootstrapError::InvalidLayers(5))
        ));
    }

    #[test]
    fn layered_startup_scene_matches_layered_window_derivation() {
        let factory = |palette, water| {
            Ok(Box::new(ProceduralTerrainGenerator::new(palette, water))
                as Box<dyn ChunkGenerator>)
        };
        let (default_scene, _) = build_streamable_generated_scene(19, 1, false, factory).unwrap();
        let (layered_one_scene, _) =
            build_streamable_generated_scene_layered(19, 1, 1, false, factory).unwrap();
        assert_eq!(default_scene.chunks, layered_one_scene.chunks);
        assert_eq!(
            default_scene
                .world
                .resident_chunk_positions()
                .collect::<Vec<_>>(),
            layered_one_scene
                .world
                .resident_chunk_positions()
                .collect::<Vec<_>>()
        );

        let (scene, source) =
            build_streamable_generated_scene_layered(19, 1, 2, false, factory).unwrap();
        assert_eq!(scene.chunks.len(), 18);
        assert!(scene.chunks.iter().any(|chunk| chunk.pos.y == 1));
        assert!(
            scene
                .chunks
                .iter()
                .all(|chunk| (0..=1).contains(&chunk.pos.y))
        );
        assert!(scene.world.chunk(ChunkPos { x: 0, y: 2, z: 0 }).is_some());
        let expected: BTreeMap<_, _> = scene
            .chunks
            .iter()
            .map(|chunk| (chunk.pos, chunk))
            .collect();
        let prepared = source
            .prepare_window_layered(
                &scene.world,
                &BTreeMap::new(),
                scene.anchor,
                1,
                2,
                1,
                &CancelToken::new(),
            )
            .unwrap();
        assert_eq!(prepared.reused_chunks, 0);
        assert_eq!(prepared.chunks.len(), 18);
        for chunk in &prepared.chunks {
            let baseline = expected[&chunk.pos];
            assert_eq!(chunk.mesh, baseline.mesh, "{:?}", chunk.pos);
            assert_eq!(
                chunk.light.bytes(),
                baseline.light.bytes(),
                "{:?}",
                chunk.pos
            );
        }
        // Layered derivation extends the halo above the visible window.
        assert!(
            prepared
                .world
                .resident_chunk_positions()
                .any(|pos| pos.y == 2)
        );
    }

    /// Overhang terrain used by the layered incremental-lighting regression: solid `0..=59`,
    /// an enclosed air cavity at `60..=67`, a stone ceiling at `68..=70`, and open air above.
    struct OverhangTerrain {
        palette: TerrainPalette,
    }

    impl ChunkGenerator for OverhangTerrain {
        fn descriptor(&self) -> GeneratorDescriptor {
            GeneratorDescriptor {
                id: Arc::from("voxy:test_overhang_tall"),
                version: 1,
                parameters_hash: 23,
            }
        }

        fn generate(
            &self,
            pos: ChunkPos,
            _seed: WorldSeed,
            cancel: &CancelToken,
        ) -> Result<GeneratedChunk, GenerationError> {
            if cancel.is_cancelled() {
                return Err(GenerationError::Cancelled);
            }
            let mut dense = vec![self.palette.air; CHUNK_VOLUME];
            if (0..=2).contains(&pos.y) {
                for ly in 0..32_usize {
                    let gy = pos.y * 32 + ly as i64;
                    if gy > 70 {
                        break;
                    }
                    if (60..=67).contains(&gy) {
                        continue;
                    }
                    for z in 0..32_usize {
                        let row = 32 * (z + 32 * ly);
                        dense[row..row + 32].fill(self.palette.stone);
                    }
                }
            }
            let blocks = PalettedBlocks::from_dense(dense)
                .map_err(|_| GenerationError::InvalidGeneratedChunk)?;
            Ok(GeneratedChunk {
                pos,
                data: ChunkData {
                    blocks,
                    block_data: BTreeMap::new(),
                },
            })
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "end-to-end layered overhang regression: full build, old dirty-only mismatch, fixed full-context rebuild and edited app path"
    )]
    fn layered_incremental_overhang_rebuild_with_full_context_matches_full_derivation() {
        let (mut scene, source) =
            build_streamable_generated_scene_layered(23, 0, 3, false, |palette, _water| {
                Ok(Box::new(OverhangTerrain { palette }))
            })
            .unwrap();
        assert_eq!(scene.chunks.len(), 3);
        let pos0 = ChunkPos { x: 0, y: 0, z: 0 };
        let pos1 = ChunkPos { x: 0, y: 1, z: 0 };
        let pos2 = ChunkPos { x: 0, y: 2, z: 0 };
        let full: BTreeMap<_, _> = scene
            .chunks
            .iter()
            .map(|chunk| (chunk.pos, chunk))
            .collect();
        let summary = |bytes: &[u8]| -> (usize, u64) {
            (
                bytes.iter().filter(|&&byte| byte != 0).count(),
                bytes.iter().map(|&byte| u64::from(byte)).sum(),
            )
        };
        // Cavity light: y0 solid, y1 top air lies under the y2 ceiling, y2 is lit above it.
        assert_eq!(summary(full[&pos0].light.bytes()), (0, 0));
        assert_eq!(summary(full[&pos1].light.bytes()), (0, 0));
        assert_eq!(summary(full[&pos2].light.bytes()), (25_600, 6_144_000));
        let registry = scene.world.registry_handle();
        let visible: Vec<ChunkPos> = scene.chunks.iter().map(|chunk| chunk.pos).collect();

        // Regression: a dirty-only vertical rebuild under the resident y2 ceiling seeds
        // direct sky into y1's cavity (the old app behavior) and disagrees with full light.
        let dirty_old: BTreeSet<ChunkPos> = [pos0, pos1].into_iter().collect();
        let dirty_positions = incremental_rebuild_positions(&visible, &dirty_old);
        assert_eq!(dirty_positions, visible);
        let old_snapshots = extract_chunk_neighborhood(&scene.world, &[pos0, pos1]);
        let old_rebuild =
            rebuild_vertical_chunks_from_snapshots(&registry, &old_snapshots, &[pos0, pos1], 1)
                .unwrap();
        let old_y1 = old_rebuild.iter().find(|chunk| chunk.pos == pos1).unwrap();
        assert_eq!(summary(old_y1.light.bytes()), (4096, 983040));
        assert_ne!(old_y1.light.bytes(), full[&pos1].light.bytes());

        // Fix: the layered rebuild uses the complete visible window; every chunk matches
        // the full layered startup derivation (lighting and mesh).
        let fixed_snapshots = extract_chunk_neighborhood(&scene.world, &visible);
        let fixed =
            rebuild_vertical_chunks_from_snapshots(&registry, &fixed_snapshots, &visible, 1)
                .unwrap();
        assert_eq!(fixed.len(), visible.len());
        for chunk in &fixed {
            assert_eq!(chunk.pos, full[&chunk.pos].pos);
            assert_eq!(
                chunk.light.bytes(),
                full[&chunk.pos].light.bytes(),
                "light mismatch at {:?}",
                chunk.pos
            );
            assert_eq!(
                chunk.mesh, full[&chunk.pos].mesh,
                "mesh mismatch at {:?}",
                chunk.pos
            );
        }

        // Simulated app edit path: edit a boundary block in y0 (dirty includes y0 and y1 but
        // not the overhang chunk y2); the full-visible layered rebuild still matches a full
        // layered window derivation after the edit.
        let air = scene
            .world
            .registry()
            .find(&ResourceKey::parse("voxy:air").unwrap())
            .unwrap();
        let receipt = scene
            .world
            .commit(voxy_world::EditTxn {
                source: voxy_world::EditSource::Simulation,
                expected: Vec::new(),
                writes: vec![voxy_world::VoxelWrite {
                    pos: voxy_core::VoxelPos {
                        x: 16,
                        y: 31,
                        z: 16,
                    },
                    block: air,
                }],
            })
            .unwrap();
        let dirty = invalidated_derived_chunks(&receipt);
        assert!(dirty.contains(&pos0));
        assert!(dirty.contains(&pos1));
        assert!(!dirty.contains(&pos2));
        let app_positions = incremental_rebuild_positions(&visible, &dirty);
        assert_eq!(app_positions, visible);
        let app_snapshots = extract_chunk_neighborhood(&scene.world, &app_positions);
        let incremental =
            rebuild_vertical_chunks_from_snapshots(&registry, &app_snapshots, &app_positions, 2)
                .unwrap();
        let expected = source
            .prepare_window_layered(
                &scene.world,
                &BTreeMap::new(),
                scene.anchor,
                0,
                3,
                2,
                &CancelToken::new(),
            )
            .unwrap();
        let expected: BTreeMap<_, _> = expected
            .chunks
            .iter()
            .map(|chunk| (chunk.pos, chunk))
            .collect();
        assert_eq!(incremental.len(), expected.len());
        for chunk in &incremental {
            let reference = expected[&chunk.pos];
            assert_eq!(
                chunk.light.bytes(),
                reference.light.bytes(),
                "edited light mismatch at {:?}",
                chunk.pos
            );
            assert_eq!(
                chunk.mesh, reference.mesh,
                "edited mesh mismatch at {:?}",
                chunk.pos
            );
        }
    }

    #[test]
    fn incremental_rebuild_positions_expands_only_layered_windows() {
        let pos0 = ChunkPos { x: 0, y: 0, z: 0 };
        let pos1 = ChunkPos { x: 0, y: 1, z: 0 };
        let pos2 = ChunkPos { x: 0, y: 2, z: 0 };
        let neighbor = ChunkPos { x: 1, y: 0, z: 0 };
        let layered = [pos0, pos1, pos2];
        let dirty = |positions: &[ChunkPos]| positions.iter().copied().collect::<BTreeSet<_>>();
        // Any visible dirty chunk in a layered window expands to the full visible set.
        assert_eq!(
            incremental_rebuild_positions(&layered, &dirty(&[pos0, pos1])),
            layered
        );
        assert_eq!(
            incremental_rebuild_positions(&layered, &dirty(&[pos2])),
            layered
        );
        assert_eq!(
            incremental_rebuild_positions(&layered, &dirty(&[pos0, neighbor])),
            layered
        );
        // Halo-only or empty dirty sets rebuild nothing.
        assert!(incremental_rebuild_positions(&layered, &dirty(&[])).is_empty());
        assert!(incremental_rebuild_positions(&layered, &dirty(&[neighbor])).is_empty());
        // Single-layer windows keep dirty-only selection.
        let single = [pos0, neighbor];
        assert_eq!(
            incremental_rebuild_positions(&single, &dirty(&[pos0])),
            vec![pos0]
        );
        assert_eq!(
            incremental_rebuild_positions(&single, &dirty(&[neighbor])),
            vec![neighbor]
        );
        assert_eq!(
            incremental_rebuild_positions(&single, &dirty(&[pos0, neighbor])),
            vec![pos0, neighbor]
        );
        // Single-layer window above y=0 still uses dirty-only selection.
        let elevated = [ChunkPos { x: 0, y: 5, z: 0 }];
        assert_eq!(
            incremental_rebuild_positions(&elevated, &dirty(&[elevated[0]])),
            vec![elevated[0]]
        );
    }
}
