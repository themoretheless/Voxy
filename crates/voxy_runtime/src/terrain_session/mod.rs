//! A bounded CPU terrain session for authoring, replay and read-only probes.
//! Every publication owns the world and its local light and mesh together.
//! No window, graphics device or filesystem access is needed here.
mod checkpoint;
mod probe;
#[cfg(test)]
mod tests;

use crate::{
    BootstrapChunk, BootstrapError, BootstrapTerrainSource, MAX_BOOTSTRAP_RADIUS,
    build_streamable_generated_scene, rebuild_bootstrap_chunks,
};
pub use checkpoint::MAX_CHECKPOINT_BYTES;
pub use probe::{Cell, Ground};
use std::collections::BTreeMap;
use voxy_core::{CancelToken, ChunkPos, VoxelPos, split_voxel};
use voxy_world::{
    ChunkSnapshot, EditSource, EditTxn, ProceduralTerrainGenerator, ResourceKey, Sample, VoxelView,
    VoxelWrite, World,
};

/// Hard limits for the portable edit set, independent of active window radius.
pub const MAX_EDITED_CHUNKS: usize = 128;
pub const MAX_BRUSH_VOXELS: usize = 4096;
pub const MAX_CENTER: i64 = 1_000_000;

#[derive(Debug, thiserror::Error)]
pub enum TerrainError {
    #[error(transparent)]
    Bootstrap(#[from] BootstrapError),
    #[error(transparent)]
    Commit(#[from] voxy_world::CommitError),
    #[error(transparent)]
    Codec(#[from] voxy_storage::CodecError),
    #[error("terrain request outside the published window or the coordinate range")]
    Outside,
    #[error("unknown terrain block {0}")]
    UnknownBlock(String),
    #[error("invalid or over-budget terrain edit")]
    Budget,
    #[error("terrain edit has no effect")]
    Unchanged,
    #[error("terrain publication mismatch at {0:?}")]
    Mismatch(ChunkPos),
    #[error("invalid, incompatible or corrupt terrain checkpoint")]
    InvalidCheckpoint,
    #[error("terrain collision probe failed: {0}")]
    Probe(String),
}

type Result<T> = std::result::Result<T, TerrainError>;

#[derive(Debug)]
pub struct TerrainSession {
    seed: u64,
    radius: i32,
    center: ChunkPos,
    source: BootstrapTerrainSource,
    world: World,
    chunks: BTreeMap<ChunkPos, BootstrapChunk>,
    // The last accepted post-image for every modified position survives
    // unloading. A full set refuses new entries instead of dropping old edits.
    edits: BTreeMap<ChunkPos, ChunkSnapshot>,
    commits: u64,
    epoch: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct TerrainEdit {
    pub commit: u64,
    pub changed_voxels: usize,
    pub changed_chunks: usize,
    pub rebuilt: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct Travel {
    pub evicted: usize,
    pub restored: usize,
    pub reused: usize,
}

fn validate_window([x, z]: [i64; 2], radius: i32) -> Result<ChunkPos> {
    if x.unsigned_abs() > MAX_CENTER as u64
        || z.unsigned_abs() > MAX_CENTER as u64
        || !(0..=MAX_BOOTSTRAP_RADIUS).contains(&radius)
    {
        return Err(TerrainError::Outside);
    }
    Ok(ChunkPos { x, y: 0, z })
}

impl TerrainSession {
    /// Start the same seeded generator as the streaming terrain test.
    ///
    /// # Errors
    /// Fails on unsupported radius, generation, lighting or mesh errors.
    pub fn new(seed: u64, radius: i32) -> Result<Self> {
        validate_window([0, 0], radius)?;
        let (scene, source) =
            build_streamable_generated_scene(seed, radius, false, |palette, water| {
                Ok(Box::new(ProceduralTerrainGenerator::new(palette, water)))
            })?;
        let initial_epoch = scene
            .chunks
            .first()
            .ok_or(TerrainError::Outside)?
            .light
            .stamp
            .lighting_epoch;
        Ok(Self {
            seed,
            radius,
            source,
            center: scene.anchor,
            world: scene.world,
            chunks: scene.chunks.into_iter().map(|c| (c.pos, c)).collect(),
            edits: BTreeMap::new(),
            commits: 0,
            epoch: initial_epoch,
        })
    }

    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }
    #[must_use]
    pub const fn center(&self) -> [i64; 2] {
        [self.center.x, self.center.z]
    }
    #[must_use]
    pub const fn anchor(&self) -> ChunkPos {
        self.center
    }
    #[must_use]
    pub const fn radius(&self) -> i32 {
        self.radius
    }
    #[must_use]
    pub const fn world(&self) -> &World {
        &self.world
    }
    pub fn chunks(&self) -> impl ExactSizeIterator<Item = &BootstrapChunk> {
        self.chunks.values()
    }
    #[must_use]
    pub fn edited_chunks(&self) -> usize {
        self.edits.len()
    }
    #[must_use]
    pub const fn commits(&self) -> u64 {
        self.commits
    }

    fn published(&self, p: VoxelPos) -> Result<&BootstrapChunk> {
        self.chunks
            .get(&split_voxel(p).0)
            .ok_or(TerrainError::Outside)
    }

    /// Recenter in horizontal chunk coordinates, retaining all edited chunks.
    ///
    /// # Errors
    /// An invalid center or a failed derivation leaves the prior window live.
    pub fn travel(&mut self, center: [i64; 2]) -> Result<Travel> {
        let pos = validate_window(center, self.radius)?;
        self.publish(self.world.clone(), pos)
    }

    fn publish(&mut self, world: World, center: ChunkPos) -> Result<Travel> {
        let epoch = self.epoch.checked_add(1).ok_or(TerrainError::Budget)?;
        let generated = self.source.generate_window(
            &world,
            &self.edits,
            center,
            self.radius,
            &CancelToken::new(),
        )?;
        let prepared = generated.derive_reusing(&world, &self.edits, epoch, &self.chunks)?;
        let stats = Travel {
            evicted: prepared.evicted.len(),
            restored: prepared.restored.len(),
            reused: prepared.reused_chunks,
        };
        let mut edits = self.edits.clone();
        for chunk in prepared.evicted {
            if !edits.contains_key(&chunk.pos) {
                return Err(TerrainError::Mismatch(chunk.pos));
            }
            edits.insert(chunk.pos, chunk);
        }
        for pos in prepared.restored {
            edits.insert(
                pos,
                prepared
                    .world
                    .chunk(pos)
                    .ok_or(TerrainError::Mismatch(pos))?,
            );
        }
        let mut chunks = BTreeMap::new();
        for c in prepared.chunks {
            if !c.matches_world(&prepared.world, epoch) {
                return Err(TerrainError::Mismatch(c.pos));
            }
            chunks.insert(c.pos, c);
        }
        self.chunks = chunks;
        self.world = prepared.world;
        self.edits = edits;
        self.epoch = epoch;
        self.center = center;
        Ok(stats)
    }

    /// Apply a single inclusive box as a bounded atomic world transaction.
    ///
    /// # Errors
    /// Rejects invisible cells (including the halo), unknown blocks, no-ops, quota
    /// overflow or any failure before light and mesh can be published together.
    pub fn fill(&mut self, min: [i64; 3], max: [i64; 3], key: &str) -> Result<TerrainEdit> {
        let volume = min.iter().zip(max).try_fold(1u64, |v, (&lo, hi)| {
            v.checked_mul(u64::try_from(hi.checked_sub(lo)?).ok()?.checked_add(1)?)
        });
        if volume.is_none_or(|n| n > MAX_BRUSH_VOXELS as u64) {
            return Err(TerrainError::Budget);
        }
        let id = ResourceKey::parse(key)
            .ok()
            .and_then(|name| self.world.registry().find(&name))
            .ok_or_else(|| TerrainError::UnknownBlock(key.to_string()))?;
        let mut writes = Vec::new();
        for x in min[0]..=max[0] {
            for z in min[2]..=max[2] {
                for y in min[1]..=max[1] {
                    let pos = VoxelPos { x, y, z };
                    self.published(pos)?;
                    let Sample::Loaded(old) = self.world.sample(pos) else {
                        return Err(TerrainError::Outside);
                    };
                    if old != id {
                        writes.push(VoxelWrite { pos, block: id });
                    }
                }
            }
        }
        if writes.is_empty() {
            return Err(TerrainError::Unchanged);
        }
        let mut world = self.world.clone();
        let receipt = world.commit(EditTxn {
            source: EditSource::Editor,
            expected: vec![],
            writes,
        })?;
        let mut edits = self.edits.clone();
        for change in &receipt.chunks {
            edits.insert(
                change.pos,
                world
                    .chunk(change.pos)
                    .ok_or(TerrainError::Mismatch(change.pos))?,
            );
        }
        if edits.len() > MAX_EDITED_CHUNKS {
            return Err(TerrainError::Budget);
        }
        let commit = receipt.commit.get();
        let next = commit.checked_add(1).ok_or(TerrainError::Budget)?;
        let checked = self.publish(world, self.center)?;
        self.edits = edits;
        self.commits = next;
        Ok(TerrainEdit {
            commit,
            changed_voxels: receipt.inverse.writes.len(),
            changed_chunks: receipt.chunks.len(),
            rebuilt: self.chunks.len() - checked.reused,
        })
    }
}
