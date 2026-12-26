//! Bounded cross-window far-LOD cache: raw macro volumes and meshes.
//!
//! Split from `far_lod.rs` to keep production files under the workspace line budget.
//! Keys, invalidation and eviction semantics are documented on [`FarLodCache`].

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use voxy_core::ChunkPos;
use voxy_mesher::ChunkMesh;
use voxy_world::{
    BlockStateId, MACRO_SKIRT_DEPTH, MACRO_VOLUME, MacroCellMask, MacroCells, MacroChunkPos,
    VoxelView, World,
};

use crate::BootstrapTerrainSource;

use super::{
    DEFAULT_FAR_LOD_CACHE_BYTES, DEFAULT_FAR_LOD_CACHE_CHUNKS, FAR_LOD_CACHE_SCHEMA, FarLodConfig,
};

/// Cumulative cache counters plus current residency for diagnostics and tests.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FarLodCacheStats {
    pub entries: usize,
    pub bytes: usize,
    pub volume_entries: usize,
    pub volume_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub volume_hits: u64,
    pub volume_misses: u64,
    pub volume_evictions: u64,
    pub config_resets: u64,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct MacroCacheKey {
    pub(super) pos: MacroChunkPos,
    pub(super) config_hash: u64,
    pub(super) cutout_hash: u64,
    pub(super) center_hash: u64,
    pub(super) neighbor_hashes: [u64; 26],
}

#[derive(Debug)]
struct CachedMacroChunk {
    key: MacroCacheKey,
    mesh: ChunkMesh,
    bytes: usize,
    last_used: u64,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct MacroVolumeKey {
    pub(super) pos: MacroChunkPos,
    pub(super) context_hash: u64,
    pub(super) source_key: u64,
}

#[derive(Debug)]
struct CachedMacroVolume {
    key: MacroVolumeKey,
    cells: Arc<MacroCells>,
    bytes: usize,
    last_used: u64,
}

/// Bounded cross-window cache of raw macro volumes and far macro-chunk meshes.
///
/// Two related layers are cached:
///
/// 1. **Raw macro volumes** (`MacroCells`, unmasked): keyed by macro position, a context
///    fingerprint (configuration, source generator/seed identity and world epoch) and the
///    identities of all `2^lod^3` constituent source chunks (resident revision or
///    deterministic generated marker). A hit skips source generation and sampling; the
///    cutout mask is applied afterwards, so moving the near/inner cutout re-masks without
///    regenerating terrain.
/// 2. **Far macro meshes** (`ChunkMesh`): keyed by macro position, configuration
///    fingerprint and 64-bit FNV-1a content fingerprints of the masked coarse volume plus
///    its 26 same-LOD neighbor volumes. Because the key covers the volume and its neighbor
///    boundary inputs, a reused mesh is identical to a fresh mesh for the same inputs.
///
/// Semantics:
///
/// * rebuilding the same window reuses every unchanged raw volume and mesh (zero source
///   generation on a warm build);
/// * camera travel reuses raw volumes whose source chunks did not change and meshes whose
///   masked content and same-LOD neighbors did not change;
/// * edits/source changes invalidate the edited macro's raw volume and mesh plus the
///   same-LOD neighbors whose face culling or ambient occlusion read the changed boundary
///   — edits inside the near cutout still change the raw volume's chunk revision but not
///   the masked content, so the mesh is reused after re-masking;
/// * changing [`FarLodConfig`], the source identity, or the world epoch clears both
///   caches (`prepare_context`);
/// * least-recently-used eviction bounds both caches independently by the same
///   `(max_chunks, max_bytes)` limits: at most `max_chunks` mesh entries and `max_chunks`
///   raw volumes, each bounded by `max_bytes` estimated bytes.
///
/// The cache assumes the block registry is immutable for its lifetime (the world registry
/// is session-constant); change [`FAR_LOD_CACHE_SCHEMA`] when mesh/volume semantics change.
#[derive(Debug)]
pub struct FarLodCache {
    entries: BTreeMap<MacroChunkPos, CachedMacroChunk>,
    bytes: usize,
    volumes: BTreeMap<MacroChunkPos, CachedMacroVolume>,
    volume_bytes: usize,
    max_chunks: usize,
    max_bytes: usize,
    context_hash: Option<u64>,
    tick: u64,
    stats: FarLodCacheStats,
}

impl Default for FarLodCache {
    fn default() -> Self {
        Self::with_limits(DEFAULT_FAR_LOD_CACHE_CHUNKS, DEFAULT_FAR_LOD_CACHE_BYTES)
    }
}

impl FarLodCache {
    /// Creates a cache with [`DEFAULT_FAR_LOD_CACHE_CHUNKS`] entries and
    /// [`DEFAULT_FAR_LOD_CACHE_BYTES`] bytes.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a cache with explicit entry and estimated-byte limits.
    ///
    /// Both the mesh cache and the raw volume cache are bounded by
    /// `max_chunks` entries and `max_bytes` estimated bytes.
    #[must_use]
    pub fn with_limits(max_chunks: usize, max_bytes: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            bytes: 0,
            volumes: BTreeMap::new(),
            volume_bytes: 0,
            max_chunks,
            max_bytes,
            context_hash: None,
            tick: 0,
            stats: FarLodCacheStats::default(),
        }
    }

    /// Number of resident cached macro meshes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true when no macro meshes are cached.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Estimated bytes currently retained by cached meshes.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Number of resident cached raw macro volumes.
    #[must_use]
    pub fn volume_len(&self) -> usize {
        self.volumes.len()
    }

    /// Estimated bytes currently retained by cached raw macro volumes.
    #[must_use]
    pub fn volume_bytes(&self) -> usize {
        self.volume_bytes
    }

    /// Configured entry limit.
    #[must_use]
    pub fn max_chunks(&self) -> usize {
        self.max_chunks
    }

    /// Configured byte limit.
    #[must_use]
    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    /// Current residency plus cumulative hit/miss/eviction/reset counters.
    #[must_use]
    pub fn stats(&self) -> FarLodCacheStats {
        FarLodCacheStats {
            entries: self.entries.len(),
            bytes: self.bytes,
            volume_entries: self.volumes.len(),
            volume_bytes: self.volume_bytes,
            ..self.stats
        }
    }

    /// Drops every entry and resets cumulative counters and configuration tracking.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
        self.volumes.clear();
        self.volume_bytes = 0;
        self.context_hash = None;
        self.tick = 0;
        self.stats = FarLodCacheStats::default();
    }

    pub(super) fn prepare_context(&mut self, context_hash: u64) {
        if let Some(previous) = self.context_hash
            && previous != context_hash
        {
            self.entries.clear();
            self.bytes = 0;
            self.volumes.clear();
            self.volume_bytes = 0;
            self.stats.config_resets += 1;
        }
        self.context_hash = Some(context_hash);
    }

    pub(super) fn lookup_volume(
        &mut self,
        pos: MacroChunkPos,
        key: &MacroVolumeKey,
    ) -> Option<Arc<MacroCells>> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some(entry) = self.volumes.get_mut(&pos)
            && entry.key == *key
        {
            entry.last_used = tick;
            self.stats.volume_hits += 1;
            return Some(Arc::clone(&entry.cells));
        }
        self.stats.volume_misses += 1;
        None
    }

    pub(super) fn insert_volume(
        &mut self,
        pos: MacroChunkPos,
        key: MacroVolumeKey,
        cells: MacroCells,
    ) -> bool {
        let bytes = MACRO_VOLUME * std::mem::size_of::<BlockStateId>();
        if self.max_chunks == 0 || bytes > self.max_bytes {
            return false;
        }
        if let Some(old) = self.volumes.remove(&pos) {
            self.volume_bytes = self.volume_bytes.saturating_sub(old.bytes);
        }
        self.tick = self.tick.wrapping_add(1);
        self.volumes.insert(
            pos,
            CachedMacroVolume {
                key,
                cells: Arc::new(cells),
                bytes,
                last_used: self.tick,
            },
        );
        self.volume_bytes = self.volume_bytes.saturating_add(bytes);
        while self.volumes.len() > self.max_chunks || self.volume_bytes > self.max_bytes {
            let victim = self
                .volumes
                .iter()
                .min_by_key(|(entry_pos, entry)| (entry.last_used, **entry_pos))
                .map(|(entry_pos, _)| *entry_pos);
            let Some(victim) = victim else {
                break;
            };
            if let Some(removed) = self.volumes.remove(&victim) {
                self.volume_bytes = self.volume_bytes.saturating_sub(removed.bytes);
                self.stats.volume_evictions += 1;
            }
        }
        true
    }

    pub(super) fn lookup(&mut self, pos: MacroChunkPos, key: &MacroCacheKey) -> Option<ChunkMesh> {
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some(entry) = self.entries.get_mut(&pos)
            && entry.key == *key
        {
            entry.last_used = tick;
            self.stats.hits += 1;
            return Some(entry.mesh.clone());
        }
        self.stats.misses += 1;
        None
    }

    pub(super) fn insert(
        &mut self,
        pos: MacroChunkPos,
        key: MacroCacheKey,
        mesh: ChunkMesh,
    ) -> bool {
        let bytes = macro_mesh_bytes(&mesh);
        if self.max_chunks == 0 || bytes > self.max_bytes {
            return false;
        }
        if let Some(old) = self.entries.remove(&pos) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        self.tick = self.tick.wrapping_add(1);
        self.entries.insert(
            pos,
            CachedMacroChunk {
                key,
                mesh,
                bytes,
                last_used: self.tick,
            },
        );
        self.bytes = self.bytes.saturating_add(bytes);
        while self.entries.len() > self.max_chunks || self.bytes > self.max_bytes {
            let victim = self
                .entries
                .iter()
                .min_by_key(|(entry_pos, entry)| (entry.last_used, **entry_pos))
                .map(|(entry_pos, _)| *entry_pos);
            let Some(victim) = victim else {
                break;
            };
            if let Some(removed) = self.entries.remove(&victim) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
                self.stats.evictions += 1;
            }
        }
        true
    }
}

fn macro_mesh_bytes(mesh: &ChunkMesh) -> usize {
    mesh.quad_count()
        .saturating_mul(std::mem::size_of::<voxy_mesher::Quad>())
        .saturating_add(256)
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv_mix(hash: &mut u64, value: u64) {
    *hash ^= value;
    *hash = hash.wrapping_mul(FNV_PRIME);
}

/// Non-zero content fingerprint of a masked macro volume.
pub(super) fn macro_content_hash(cells: &MacroCells) -> u64 {
    let mut hash = FNV_OFFSET;
    for &block in cells.iter() {
        fnv_mix(&mut hash, u64::from(block.get()));
    }
    hash | 1
}

/// Non-zero fingerprint of the mesh-relevant far-LOD configuration.
pub(super) fn config_fingerprint(config: &FarLodConfig) -> u64 {
    let mut hash = FNV_OFFSET;
    fnv_mix(&mut hash, FAR_LOD_CACHE_SCHEMA);
    for layer in &config.layers {
        fnv_mix(&mut hash, u64::from(layer.lod));
        fnv_mix(&mut hash, layer.radius_macros as u64);
    }
    fnv_mix(&mut hash, u64::from(MACRO_SKIRT_DEPTH));
    hash | 1
}

/// Non-zero fingerprint of a macro cutout bitmask.
pub(super) fn macro_mask_hash(mask: &MacroCellMask) -> u64 {
    let mut hash = FNV_OFFSET;
    for &word in mask {
        fnv_mix(&mut hash, word);
    }
    hash | 1
}

/// Fingerprint of the deterministic source generator/seed identity plus world epoch.
fn source_fingerprint(source: &BootstrapTerrainSource, world: &World) -> u64 {
    let mut hash = FNV_OFFSET;
    for byte in format!("{source:?}").bytes() {
        fnv_mix(&mut hash, u64::from(byte));
    }
    fnv_mix(&mut hash, world.epoch().get());
    hash | 1
}

pub(super) fn cache_context_fingerprint(
    config_hash: u64,
    source: &BootstrapTerrainSource,
    world: &World,
) -> u64 {
    let mut hash = FNV_OFFSET;
    fnv_mix(&mut hash, config_hash);
    fnv_mix(&mut hash, source_fingerprint(source, world));
    hash | 1
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ChunkIdentity {
    Resident(u64),
    Generated,
}

pub(super) fn collect_chunk_identities(
    world: &World,
    chunks: &BTreeSet<ChunkPos>,
) -> BTreeMap<ChunkPos, ChunkIdentity> {
    chunks
        .iter()
        .map(|&chunk| {
            let identity = match world.chunk(chunk) {
                Some(snapshot) => ChunkIdentity::Resident(snapshot.revision.get()),
                None => ChunkIdentity::Generated,
            };
            (chunk, identity)
        })
        .collect()
}

/// Source identity key for one raw macro volume: every constituent chunk position plus its
/// resident revision (or deterministic generated marker).
pub(super) fn volume_source_key(
    chunks: &[ChunkPos],
    identities: &BTreeMap<ChunkPos, ChunkIdentity>,
) -> u64 {
    let mut hash = FNV_OFFSET;
    for chunk in chunks {
        fnv_mix(&mut hash, chunk.x as u64);
        fnv_mix(&mut hash, chunk.y as u64);
        fnv_mix(&mut hash, chunk.z as u64);
        match identities.get(chunk) {
            Some(ChunkIdentity::Resident(revision)) => {
                fnv_mix(&mut hash, 1);
                fnv_mix(&mut hash, *revision);
            }
            Some(ChunkIdentity::Generated) | None => fnv_mix(&mut hash, 0),
        }
    }
    hash | 1
}
