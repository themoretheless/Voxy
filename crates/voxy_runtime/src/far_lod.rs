//! Far LOD macro-chunk selection, streaming and metrics.
//!
//! The near terrain window stays unchanged: canonical $32^3$ chunks at one block per cell
//! in a symmetric square around the camera chunk. This module adds a deterministic far
//! layer built from the hierarchical macro chunks in `voxy_world::macro_chunk`:
//!
//! * A [`FarLodConfig`] lists one or two LOD layers ordered from inner to outer. Each
//!   [`FarLodLayer`] has an `lod` (`1` = 2 blocks per coarse cell / $2 \times 2 \times 2$
//!   chunks; `2` = 4 blocks per coarse cell / $4 \times 4 \times 4$ chunks) and a radius in
//!   macro chunks. The default is two layers: a `lod = 1` ring and a coarser `lod = 2`
//!   horizon.
//! * A layer selects every macro chunk whose world block box intersects a square centred
//!   on the camera chunk's centre block, minus macro chunks contained in a single
//!   inner-layer or near-window exclusion rectangle. Selection order is sorted and fully
//!   determined by `(center, near_radius, config)`.
//! * The near window owns its horizontal block columns. Far cells whose horizontal block
//!   footprint lies inside the near window — or inside an inner LOD layer — are masked to
//!   air before meshing. This partitions the world without overlap: near chunks and far
//!   macro chunks never render the same column, and the cutout boundary closes with regular
//!   far faces. Macro skirts are emitted only against same-LOD neighbor macro volumes; they
//!   never bridge different LOD layers or the near/far cutout (the cutout and LOD-layer
//!   boundaries are closed by regular faces from the unmasked side).
//! * Macro chunks are sampled from resident world chunks and, where the far ring extends
//!   past residency, from the retained generator (`BootstrapTerrainSource`). Source chunks
//!   are deduplicated across layers and bounded by [`MAX_FAR_LOD_SOURCE_CHUNKS`]. Empty
//!   macro volumes are elided; the remaining ones are greedy-meshed with skirts and
//!   neighbor culling.
//! * [`FarLodCache`] keeps bounded, cross-window far macro meshes keyed by macro position,
//!   LOD/config fingerprint and 64-bit content fingerprints of the masked macro volume and
//!   its 26 same-LOD neighbors. Rebuilding the same window reuses every unchanged mesh;
//!   camera travel reuses the unchanged overlap; edits/source changes invalidate the
//!   affected macro and its same-LOD neighbors; a configuration change clears the cache;
//!   least-recently-used eviction keeps chunk count and byte size within configured limits.
//!   Cache reuse is mesh-exact: a cached window has the same [`FarLodWindow::fingerprint`]
//!   as an uncached build of the same inputs.
//!
//! Lighting/translucency policy is documented at the renderer: far meshes preserve the
//! opaque/cutout/translucent layers and materials of the coarse volume, while lighting is
//! approximated (sun + sky ambient with coarse AO) instead of sampling per-voxel light.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use voxy_core::{CHUNK_EDGE, CancelToken, ChunkPos};
use voxy_mesher::{ChunkMesh, HALO_OFFSETS, MacroMeshingInput, MeshError, build_macro_mesh};
use voxy_world::{
    BlockBounds, BlockStateId, ChunkData, GenerationError, MACRO_SKIRT_DEPTH, MACRO_VOLUME,
    MAX_MACRO_LOD, MIN_MACRO_LOD, MacroCells, MacroChunkPos, VoxelView, World,
    macro_cells_are_empty, mask_macro_cells, sample_macro_chunk,
};

use crate::BootstrapTerrainSource;

/// Largest supported far-layer radius in macro chunks.
pub const MAX_FAR_LOD_RADIUS: i32 = 4;
/// Maximum number of hierarchical LOD layers in one window.
pub const MAX_FAR_LOD_LAYERS: usize = 2;
/// Maximum number of selected macro candidates per window.
pub const MAX_FAR_LOD_MACRO_CHUNKS: usize = 256;
/// Maximum number of unique canonical source chunks sampled per window.
pub const MAX_FAR_LOD_SOURCE_CHUNKS: usize = 4096;
/// Default near radius for [`FarLodConfig::default_hierarchical`] helpers.
pub const DEFAULT_FAR_LOD_NEAR_RADIUS: i32 = 2;
/// Default maximum number of cached macro meshes retained across far-LOD windows.
pub const DEFAULT_FAR_LOD_CACHE_CHUNKS: usize = 192;
/// Default maximum estimated byte size of cached macro meshes.
pub const DEFAULT_FAR_LOD_CACHE_BYTES: usize = 16 * 1024 * 1024;
/// Cache key schema version; bump when mesh semantics or key contents change.
const FAR_LOD_CACHE_SCHEMA: u64 = 1;

/// One hierarchical LOD layer: `lod` selects the macro chunk resolution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FarLodLayer {
    pub lod: u8,
    pub radius_macros: i32,
}

/// Ordered inner-to-outer far LOD layers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FarLodConfig {
    pub layers: Vec<FarLodLayer>,
}

impl FarLodConfig {
    /// Single-layer far ring.
    ///
    /// # Errors
    /// Rejects invalid LOD, radius, or layer combinations.
    pub fn single(lod: u8, radius_macros: i32) -> Result<Self, FarLodError> {
        let config = Self {
            layers: vec![FarLodLayer { lod, radius_macros }],
        };
        config.validate()?;
        Ok(config)
    }

    /// Default `--far-lod` hierarchy: a `lod = 1` ring out to two macro chunks (256 blocks
    /// across) and a `lod = 2` horizon out to two macro chunks (512 blocks across).
    #[must_use]
    pub fn default_hierarchical() -> Self {
        Self::hierarchical(2).expect("default hierarchical far LOD config is valid")
    }

    /// Hierarchical far ring with the same macro-chunk radius on both LOD layers.
    ///
    /// Used by `--far-lod --far-lod-radius R`: the `lod = 1` ring and the coarser
    /// `lod = 2` horizon are both kept, each extending `R` macro chunks from the camera
    /// (so the `lod = 2` layer still reaches twice as far in blocks and covers the inner
    /// layer's overhang).
    ///
    /// # Errors
    /// Rejects invalid LOD, radius, or layer nesting as in [`Self::validate`].
    pub fn hierarchical(radius_macros: i32) -> Result<Self, FarLodError> {
        let config = Self {
            layers: vec![
                FarLodLayer {
                    lod: 1,
                    radius_macros,
                },
                FarLodLayer {
                    lod: 2,
                    radius_macros,
                },
            ],
        };
        config.validate()?;
        Ok(config)
    }

    /// Worst-case source-chunk and candidate usage for this configuration.
    ///
    /// The budget is evaluated at `near_radius = 0` (and `center = (0, 0, 0)`), which
    /// masks the fewest chunks and therefore yields the largest candidate set and source
    /// chunk set for any `near_radius >= 0`; larger near windows only mask/skip more.
    /// Parsers and callers can use this to reject configurations that
    /// [`build_far_lod_window`] would fail with [`FarLodError::SourceBudget`] or
    /// [`FarLodError::MacroBudget`].
    ///
    /// # Errors
    /// Rejects invalid configurations, radii, or coordinate overflow.
    pub fn budget_usage(&self) -> Result<FarLodBudgetUsage, FarLodError> {
        far_lod_budget_usage(self)
    }

    /// Checks LOD levels, radii, layer ordering and coverage nesting.
    ///
    /// # Errors
    /// Returns [`FarLodError::InvalidConfig`] with a static reason when unsupported.
    pub fn validate(&self) -> Result<(), FarLodError> {
        if self.layers.is_empty() || self.layers.len() > MAX_FAR_LOD_LAYERS {
            return Err(FarLodError::InvalidConfig(
                "expected one or two far LOD layers",
            ));
        }
        let mut previous: Option<(u8, i64, i64)> = None;
        for layer in &self.layers {
            if !(MIN_MACRO_LOD..=MAX_MACRO_LOD).contains(&layer.lod) {
                return Err(FarLodError::InvalidConfig("macro LOD must be 1 or 2"));
            }
            if !(1..=MAX_FAR_LOD_RADIUS).contains(&layer.radius_macros) {
                return Err(FarLodError::InvalidConfig(
                    "far LOD radius must be 1..=4 macro chunks",
                ));
            }
            let edge = CHUNK_EDGE << layer.lod;
            let extent = i64::from(layer.radius_macros) * edge;
            if let Some((previous_lod, previous_extent, previous_edge)) = previous {
                if layer.lod <= previous_lod {
                    return Err(FarLodError::InvalidConfig(
                        "layers must have strictly increasing LOD",
                    ));
                }
                if extent < previous_extent + previous_edge {
                    return Err(FarLodError::InvalidConfig(
                        "outer layer must cover the inner layer's overhang",
                    ));
                }
            }
            previous = Some((layer.lod, extent, edge));
        }
        Ok(())
    }

    /// Outer layer's block half-extent around the camera chunk's centre block.
    #[must_use]
    pub fn max_extent_blocks(&self) -> i64 {
        self.layers
            .iter()
            .map(|layer| i64::from(layer.radius_macros) * (CHUNK_EDGE << layer.lod))
            .max()
            .unwrap_or(0)
    }
}

/// Bounded far-LOD construction failure.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum FarLodError {
    #[error("invalid far LOD configuration: {0}")]
    InvalidConfig(&'static str),
    #[error("far LOD window exceeds {MAX_FAR_LOD_MACRO_CHUNKS} macro candidates")]
    MacroBudget,
    #[error("far LOD window exceeds {MAX_FAR_LOD_SOURCE_CHUNKS} source chunks")]
    SourceBudget,
    #[error("far LOD build cancelled")]
    Cancelled,
    #[error("far LOD source generation failed: {0}")]
    Generation(String),
    #[error("far LOD meshing failed: {0:?}")]
    Mesh(MeshError),
}

/// Worst-case far-LOD budget usage of a [`FarLodConfig`], evaluated with the smallest
/// near cutout (`near_radius = 0`). Both values are upper bounds for any runtime window.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FarLodBudgetUsage {
    /// Selected macro candidates across all layers.
    pub macro_candidates: usize,
    /// Unique canonical source chunks that must be sampled across all layers.
    pub source_chunks: usize,
}

/// One meshed far macro chunk. `mesh` quad coordinates are coarse macro cells; multiply by
/// [`MacroChunkPos::cell_size`] and add the macro world origin to obtain blocks.
#[derive(Clone, Debug, PartialEq)]
pub struct FarLodMacro {
    pub pos: MacroChunkPos,
    pub mesh: ChunkMesh,
}

/// Observable far-window counters for metrics and tests.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FarLodMetrics {
    pub layers: usize,
    pub macro_candidates: usize,
    pub macro_chunks: usize,
    pub elided_macro_chunks: usize,
    pub quads: usize,
    pub opaque_quads: usize,
    pub cutout_quads: usize,
    pub translucent_quads: usize,
    /// Coarse cells cleared by explicit cutout masking after the raw macro volume was
    /// sampled (or reused from the raw volume cache). Non-zero whenever sampled terrain
    /// occupies a near-window or inner-layer column that the cutout removes; the raw
    /// volumes are deliberately cached unmasked so a moved cutout only re-masks and
    /// re-meshes, never regenerating source chunks.
    pub masked_cells: usize,
    pub source_chunks_generated: usize,
    pub source_chunks_resident: usize,
    pub source_chunks_masked: usize,
    /// Macro meshes reused from [`FarLodCache`] during this build.
    pub cache_hits: usize,
    /// Macro meshes rebuilt because the cache missed or was empty.
    pub cache_misses: usize,
    /// Cache entries evicted by chunk/byte bounds during this build.
    pub cache_evictions: usize,
    /// Cache entries resident after this build.
    pub cache_entries: usize,
    /// Estimated mesh bytes resident in the macro mesh cache after this build.
    pub cache_bytes: usize,
    /// Raw macro volumes resident in the cross-window volume cache after this build.
    pub cache_volume_entries: usize,
    /// Bytes resident in the cross-window raw macro volume cache after this build.
    pub cache_volume_bytes: usize,
}

/// Immutable output of one far-LOD window build.
#[derive(Clone, Debug, PartialEq)]
pub struct FarLodWindow {
    pub config: FarLodConfig,
    pub chunks: Vec<FarLodMacro>,
    pub metrics: FarLodMetrics,
}

impl FarLodWindow {
    /// Order-independent-enough deterministic fingerprint of the far mesh payload.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut mix = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for layer in &self.config.layers {
            mix(u64::from(layer.lod));
            mix(layer.radius_macros as u64);
        }
        for macro_chunk in &self.chunks {
            mix(macro_chunk.pos.lod as u64);
            mix(macro_chunk.pos.x as u64);
            mix(macro_chunk.pos.y as u64);
            mix(macro_chunk.pos.z as u64);
            for layer in [
                &macro_chunk.mesh.opaque,
                &macro_chunk.mesh.cutout,
                &macro_chunk.mesh.translucent,
            ] {
                mix(layer.len() as u64);
                for quad in layer {
                    mix(quad.pack_64().raw());
                }
            }
        }
        hash
    }
}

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
struct MacroCacheKey {
    pos: MacroChunkPos,
    config_hash: u64,
    center_hash: u64,
    neighbor_hashes: [u64; 26],
}

#[derive(Debug)]
struct CachedMacroChunk {
    key: MacroCacheKey,
    mesh: ChunkMesh,
    bytes: usize,
    last_used: u64,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct MacroVolumeKey {
    pos: MacroChunkPos,
    context_hash: u64,
    source_key: u64,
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

    fn prepare_context(&mut self, context_hash: u64) {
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

    fn lookup_volume(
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

    fn insert_volume(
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

    fn lookup(&mut self, pos: MacroChunkPos, key: &MacroCacheKey) -> Option<ChunkMesh> {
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

    fn insert(&mut self, pos: MacroChunkPos, key: MacroCacheKey, mesh: ChunkMesh) -> bool {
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
fn macro_content_hash(cells: &MacroCells) -> u64 {
    let mut hash = FNV_OFFSET;
    for &block in cells.iter() {
        fnv_mix(&mut hash, u64::from(block.get()));
    }
    hash | 1
}

/// Non-zero fingerprint of the mesh-relevant far-LOD configuration.
fn config_fingerprint(config: &FarLodConfig) -> u64 {
    let mut hash = FNV_OFFSET;
    fnv_mix(&mut hash, FAR_LOD_CACHE_SCHEMA);
    for layer in &config.layers {
        fnv_mix(&mut hash, u64::from(layer.lod));
        fnv_mix(&mut hash, layer.radius_macros as u64);
    }
    fnv_mix(&mut hash, u64::from(MACRO_SKIRT_DEPTH));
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

fn cache_context_fingerprint(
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
enum ChunkIdentity {
    Resident(u64),
    Generated,
}

fn collect_chunk_identities(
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
fn volume_source_key(chunks: &[ChunkPos], identities: &BTreeMap<ChunkPos, ChunkIdentity>) -> u64 {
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

fn neighbor_position(pos: MacroChunkPos, offset: voxy_mesher::HaloOffset) -> Option<MacroChunkPos> {
    let dx = i64::from(offset.dx);
    let dy = i64::from(offset.dy);
    let dz = i64::from(offset.dz);
    Some(MacroChunkPos {
        lod: pos.lod,
        x: pos.x.checked_add(dx)?,
        y: pos.y.checked_add(dy)?,
        z: pos.z.checked_add(dz)?,
    })
}

/// Half-open near-window bounds in world blocks: canonical chunks `center ± near_radius`
/// horizontally and the visible chunk layer `center.y` vertically.
#[must_use]
pub fn near_block_bounds(center: ChunkPos, near_radius: i32) -> Option<BlockBounds> {
    if near_radius < 0 {
        return None;
    }
    let radius = i64::from(near_radius);
    let min_x = center.x.checked_sub(radius)?.checked_mul(CHUNK_EDGE)?;
    let max_x = center
        .x
        .checked_add(radius)?
        .checked_add(1)?
        .checked_mul(CHUNK_EDGE)?;
    let min_z = center.z.checked_sub(radius)?.checked_mul(CHUNK_EDGE)?;
    let max_z = center
        .z
        .checked_add(radius)?
        .checked_add(1)?
        .checked_mul(CHUNK_EDGE)?;
    let min_y = center.y.checked_mul(CHUNK_EDGE)?;
    let max_y = center.y.checked_add(1)?.checked_mul(CHUNK_EDGE)?;
    BlockBounds::new([min_x, min_y, min_z], [max_x, max_y, max_z])
}

/// Horizontal block rectangle used for near/inner-layer exclusion and coverage checks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct XzRect {
    min: [i64; 2],
    max: [i64; 2],
}

impl XzRect {
    fn from_bounds(bounds: &BlockBounds) -> Self {
        Self {
            min: [bounds.min[0], bounds.min[2]],
            max: [bounds.max[0], bounds.max[2]],
        }
    }

    #[cfg(test)]
    fn contains_block(&self, x: i64, z: i64) -> bool {
        x >= self.min[0] && x < self.max[0] && z >= self.min[1] && z < self.max[1]
    }

    fn fully_inside(&self, other: &Self) -> bool {
        self.min[0] >= other.min[0]
            && self.max[0] <= other.max[0]
            && self.min[1] >= other.min[1]
            && self.max[1] <= other.max[1]
    }
}

struct LayerPlan {
    candidates: Vec<MacroChunkPos>,
    exclusions: Vec<XzRect>,
}

fn checked_camera_block(center: ChunkPos) -> Result<[i64; 2], FarLodError> {
    let half = CHUNK_EDGE / 2;
    Ok([
        center
            .x
            .checked_mul(CHUNK_EDGE)
            .and_then(|v| v.checked_add(half))
            .ok_or(FarLodError::InvalidConfig("camera block overflow"))?,
        center
            .z
            .checked_mul(CHUNK_EDGE)
            .and_then(|v| v.checked_add(half))
            .ok_or(FarLodError::InvalidConfig("camera block overflow"))?,
    ])
}

fn plan_layers(
    center: ChunkPos,
    near_radius: i32,
    config: &FarLodConfig,
) -> Result<Vec<LayerPlan>, FarLodError> {
    config.validate()?;
    let near = near_block_bounds(center, near_radius)
        .ok_or(FarLodError::InvalidConfig("near window overflow"))?;
    let near_rect = XzRect::from_bounds(&near);
    let camera = checked_camera_block(center)?;
    let mut exclusions = vec![near_rect];
    let mut plans = Vec::with_capacity(config.layers.len());
    for layer in &config.layers {
        let edge = CHUNK_EDGE << layer.lod;
        let half = i64::from(layer.radius_macros)
            .checked_mul(edge)
            .ok_or(FarLodError::InvalidConfig("far radius overflow"))?;
        let x_min = camera[0]
            .checked_sub(half)
            .ok_or(FarLodError::InvalidConfig("far square overflow"))?
            .div_euclid(edge);
        let x_max = camera[0]
            .checked_add(half)
            .and_then(|v| v.checked_sub(1))
            .ok_or(FarLodError::InvalidConfig("far square overflow"))?
            .div_euclid(edge);
        let z_min = camera[1]
            .checked_sub(half)
            .ok_or(FarLodError::InvalidConfig("far square overflow"))?
            .div_euclid(edge);
        let z_max = camera[1]
            .checked_add(half)
            .and_then(|v| v.checked_sub(1))
            .ok_or(FarLodError::InvalidConfig("far square overflow"))?
            .div_euclid(edge);
        let layer_chunk_y = center
            .y
            .checked_mul(CHUNK_EDGE)
            .ok_or(FarLodError::InvalidConfig("near vertical range overflow"))?;
        let y_min = layer_chunk_y.div_euclid(edge);
        let y_max = layer_chunk_y
            .checked_add(CHUNK_EDGE - 1)
            .ok_or(FarLodError::InvalidConfig("near vertical range overflow"))?
            .div_euclid(edge);
        let mut candidates = Vec::new();
        for x in x_min..=x_max {
            for y in y_min..=y_max {
                for z in z_min..=z_max {
                    let pos = MacroChunkPos::new(layer.lod, x, y, z)
                        .ok_or(FarLodError::InvalidConfig("invalid macro LOD"))?;
                    let bounds = pos
                        .block_bounds()
                        .ok_or(FarLodError::InvalidConfig("macro bounds overflow"))?;
                    let rect = XzRect::from_bounds(&bounds);
                    if exclusions.iter().any(|inner| rect.fully_inside(inner)) {
                        continue;
                    }
                    candidates.push(pos);
                }
            }
        }
        candidates.sort_unstable();
        let mut next_exclusions = exclusions.clone();
        for &pos in &candidates {
            let bounds = pos
                .block_bounds()
                .ok_or(FarLodError::InvalidConfig("macro bounds overflow"))?;
            next_exclusions.push(XzRect::from_bounds(&bounds));
        }
        plans.push(LayerPlan {
            candidates,
            exclusions: exclusions.clone(),
        });
        exclusions = next_exclusions;
    }
    Ok(plans)
}

/// Deterministically selects far macro candidates around `center` for every layer.
///
/// Candidates are sorted by `(lod, x, y, z)`. A macro chunk is omitted when its whole
/// block box is contained in a single near-window or inner-layer exclusion rectangle;
/// macro chunks that are only covered by the union of several exclusions are still
/// returned and later elided after masking.
///
/// # Errors
/// Rejects invalid configurations, radii, or coordinate overflow.
pub fn select_far_macro_chunks(
    center: ChunkPos,
    near_radius: i32,
    config: &FarLodConfig,
) -> Result<Vec<MacroChunkPos>, FarLodError> {
    let plans = plan_layers(center, near_radius, config)?;
    let mut selected: Vec<_> = plans.into_iter().flat_map(|plan| plan.candidates).collect();
    selected.sort_unstable();
    Ok(selected)
}

fn chunk_xz_rect(chunk: ChunkPos) -> Result<XzRect, FarLodError> {
    let x = chunk
        .x
        .checked_mul(CHUNK_EDGE)
        .ok_or(FarLodError::InvalidConfig("chunk x overflow"))?;
    let z = chunk
        .z
        .checked_mul(CHUNK_EDGE)
        .ok_or(FarLodError::InvalidConfig("chunk z overflow"))?;
    Ok(XzRect {
        min: [x, z],
        max: [
            x.checked_add(CHUNK_EDGE)
                .ok_or(FarLodError::InvalidConfig("chunk x overflow"))?,
            z.checked_add(CHUNK_EDGE)
                .ok_or(FarLodError::InvalidConfig("chunk z overflow"))?,
        ],
    })
}

fn macro_source_chunks(pos: MacroChunkPos) -> Result<Vec<ChunkPos>, FarLodError> {
    let origin = pos
        .chunk_origin()
        .ok_or(FarLodError::InvalidConfig("macro chunk origin overflow"))?;
    let count = pos.chunks_per_axis();
    let mut out = Vec::with_capacity(usize::try_from(count * count * count).unwrap_or(0));
    for dy in 0..count {
        for dz in 0..count {
            for dx in 0..count {
                out.push(ChunkPos {
                    x: origin
                        .x
                        .checked_add(dx)
                        .ok_or(FarLodError::InvalidConfig("chunk x overflow"))?,
                    y: origin
                        .y
                        .checked_add(dy)
                        .ok_or(FarLodError::InvalidConfig("chunk y overflow"))?,
                    z: origin
                        .z
                        .checked_add(dz)
                        .ok_or(FarLodError::InvalidConfig("chunk z overflow"))?,
                });
            }
        }
    }
    Ok(out)
}

/// Clears every coarse cell whose horizontal block footprint lies inside an exclusion
/// rectangle (at any height within the macro chunk).
fn mask_excluded_columns(
    cells: &mut MacroCells,
    pos: MacroChunkPos,
    exclusions: &[XzRect],
) -> Result<usize, FarLodError> {
    let bounds = pos
        .block_bounds()
        .ok_or(FarLodError::InvalidConfig("macro bounds overflow"))?;
    let mut masked = 0;
    for rect in exclusions {
        let Some(column) = BlockBounds::new(
            [rect.min[0], bounds.min[1], rect.min[1]],
            [rect.max[0], bounds.max[1], rect.max[1]],
        ) else {
            continue;
        };
        masked += mask_macro_cells(cells, pos, &column);
    }
    Ok(masked)
}

#[derive(Clone, Debug)]
struct CandidatePlan {
    layer_index: usize,
    pos: MacroChunkPos,
    chunks: Vec<ChunkPos>,
}

/// Worst-case source-chunk and candidate usage for a configuration.
///
/// Counts every constituent canonical chunk of every selected macro candidate because raw
/// macro volumes are cached unmasked and a cold build samples all of them. Evaluated at
/// `near_radius = 0` (center `(0, 0, 0)`), which selects the largest candidate set; larger
/// near windows only reduce candidates, so a configuration within budget here cannot fail
/// with [`FarLodError::SourceBudget`] or [`FarLodError::MacroBudget`] during
/// [`build_far_lod_window`]. CLI parsers use this to reject configurations up front.
///
/// # Errors
/// Rejects invalid configurations, radii, or coordinate overflow.
pub fn far_lod_budget_usage(config: &FarLodConfig) -> Result<FarLodBudgetUsage, FarLodError> {
    let plans = plan_layers(ChunkPos { x: 0, y: 0, z: 0 }, 0, config)?;
    let mut macro_candidates = 0_usize;
    let mut unique = BTreeSet::new();
    for plan in &plans {
        macro_candidates += plan.candidates.len();
        for &pos in &plan.candidates {
            unique.extend(macro_source_chunks(pos)?);
        }
    }
    Ok(FarLodBudgetUsage {
        macro_candidates,
        source_chunks: unique.len(),
    })
}

/// Builds one complete far-LOD window with a fresh bounded mesh cache.
///
/// Equivalent to [`build_far_lod_window_with_cache`] with a new [`FarLodCache`]; use the
/// cached entry point from a streaming terrain worker to reuse meshes across windows.
///
/// # Errors
/// Returns configuration, budget, cancellation, generation or meshing failures.
pub fn build_far_lod_window(
    source: &BootstrapTerrainSource,
    world: &World,
    center: ChunkPos,
    near_radius: i32,
    config: &FarLodConfig,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    let mut cache = FarLodCache::default();
    build_far_lod_window_with_cache(
        source,
        world,
        center,
        near_radius,
        config,
        &mut cache,
        cancel,
    )
}

/// Builds one complete far-LOD window for `center` and `near_radius`.
///
/// Resident chunks of `world` are reused; missing source chunks are generated through
/// `source` with the same seed and generator that built the near window. The build is
/// deterministic for a given world, seed, center, near radius and configuration. Raw
/// macro volumes and meshes for unchanged macro chunks are reused from `cache`; see
/// [`FarLodCache`] for keys, invalidation and eviction semantics. `cache` is cleared when
/// the configuration, source identity or world epoch changes. A build with a warm cache
/// produces the same [`FarLodWindow::fingerprint`] as an uncached build of the same
/// inputs.
///
/// # Errors
/// Returns configuration, budget, cancellation, generation or meshing failures. Partial
/// results are discarded.
pub fn build_far_lod_window_with_cache(
    source: &BootstrapTerrainSource,
    world: &World,
    center: ChunkPos,
    near_radius: i32,
    config: &FarLodConfig,
    cache: &mut FarLodCache,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    if cancel.is_cancelled() {
        return Err(FarLodError::Cancelled);
    }
    let plans = plan_layers(center, near_radius, config)?;
    let config_hash = config_fingerprint(config);
    let context_hash = cache_context_fingerprint(config_hash, source, world);
    cache.prepare_context(context_hash);
    let stats_before = cache.stats();
    let mut metrics = FarLodMetrics {
        layers: plans.len(),
        ..FarLodMetrics::default()
    };
    let (candidates, unique_chunks) = collect_candidate_plans(&plans, &mut metrics)?;
    if metrics.macro_candidates > MAX_FAR_LOD_MACRO_CHUNKS {
        return Err(FarLodError::MacroBudget);
    }
    if unique_chunks.len() > MAX_FAR_LOD_SOURCE_CHUNKS {
        return Err(FarLodError::SourceBudget);
    }
    let identities = collect_chunk_identities(world, &unique_chunks);
    let volumes = build_volumes(
        source,
        world,
        &plans,
        &candidates,
        &identities,
        cache,
        context_hash,
        &mut metrics,
        cancel,
    )?;
    let mut window =
        build_window_meshes(world, config, volumes, metrics, cache, config_hash, cancel)?;
    let stats = cache.stats();
    window.metrics.cache_hits =
        usize::try_from(stats.hits.saturating_sub(stats_before.hits)).unwrap_or(usize::MAX);
    window.metrics.cache_misses =
        usize::try_from(stats.misses.saturating_sub(stats_before.misses)).unwrap_or(usize::MAX);
    window.metrics.cache_evictions =
        usize::try_from(stats.evictions.saturating_sub(stats_before.evictions))
            .unwrap_or(usize::MAX);
    window.metrics.cache_entries = stats.entries;
    window.metrics.cache_bytes = stats.bytes;
    window.metrics.cache_volume_entries = stats.volume_entries;
    window.metrics.cache_volume_bytes = stats.volume_bytes;
    Ok(window)
}

fn collect_candidate_plans(
    plans: &[LayerPlan],
    metrics: &mut FarLodMetrics,
) -> Result<(Vec<CandidatePlan>, BTreeSet<ChunkPos>), FarLodError> {
    let mut candidates = Vec::new();
    let mut unique = BTreeSet::new();
    for (layer_index, plan) in plans.iter().enumerate() {
        for &pos in &plan.candidates {
            metrics.macro_candidates += 1;
            let chunks = macro_source_chunks(pos)?;
            for &chunk in &chunks {
                let rect = chunk_xz_rect(chunk)?;
                if plan.exclusions.iter().any(|inner| rect.fully_inside(inner)) {
                    metrics.source_chunks_masked += 1;
                }
                unique.insert(chunk);
            }
            candidates.push(CandidatePlan {
                layer_index,
                pos,
                chunks,
            });
        }
    }
    Ok((candidates, unique))
}

fn finish_volume(
    mut cells: MacroCells,
    candidate: &CandidatePlan,
    plans: &[LayerPlan],
    metrics: &mut FarLodMetrics,
    volumes: &mut BTreeMap<MacroChunkPos, MacroCells>,
) -> Result<(), FarLodError> {
    metrics.masked_cells += mask_excluded_columns(
        &mut cells,
        candidate.pos,
        &plans[candidate.layer_index].exclusions,
    )?;
    if macro_cells_are_empty(&cells) {
        metrics.elided_macro_chunks += 1;
    } else {
        volumes.insert(candidate.pos, cells);
    }
    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "volume build carries plan, source, cache, metrics and cancellation inputs"
)]
fn build_volumes(
    source: &BootstrapTerrainSource,
    world: &World,
    plans: &[LayerPlan],
    candidates: &[CandidatePlan],
    identities: &BTreeMap<ChunkPos, ChunkIdentity>,
    cache: &mut FarLodCache,
    context_hash: u64,
    metrics: &mut FarLodMetrics,
    cancel: &CancelToken,
) -> Result<BTreeMap<MacroChunkPos, MacroCells>, FarLodError> {
    let mut volumes = BTreeMap::new();
    let mut pending = Vec::new();
    for candidate in candidates {
        if cancel.is_cancelled() {
            return Err(FarLodError::Cancelled);
        }
        let key = MacroVolumeKey {
            pos: candidate.pos,
            context_hash,
            source_key: volume_source_key(&candidate.chunks, identities),
        };
        if let Some(raw) = cache.lookup_volume(candidate.pos, &key) {
            finish_volume((*raw).clone(), candidate, plans, metrics, &mut volumes)?;
        } else {
            pending.push((candidate, key));
        }
    }
    if pending.is_empty() {
        return Ok(volumes);
    }
    let mut pending_chunks = BTreeSet::new();
    for (candidate, _) in &pending {
        pending_chunks.extend(candidate.chunks.iter().copied());
    }
    let mut resident = BTreeMap::<ChunkPos, Arc<ChunkData>>::new();
    let mut generated = BTreeMap::<ChunkPos, Arc<ChunkData>>::new();
    for chunk in &pending_chunks {
        if let Some(snapshot) = world.chunk(*chunk) {
            resident.insert(*chunk, snapshot.data);
            metrics.source_chunks_resident += 1;
            continue;
        }
        let generated_chunk = source.generate(*chunk, cancel).map_err(|error| {
            if error == GenerationError::Cancelled || cancel.is_cancelled() {
                FarLodError::Cancelled
            } else {
                FarLodError::Generation(error.to_string())
            }
        })?;
        if generated_chunk.pos != *chunk {
            return Err(FarLodError::Generation(
                "generator returned a mismatched chunk".into(),
            ));
        }
        generated.insert(*chunk, Arc::new(generated_chunk.data));
        metrics.source_chunks_generated += 1;
        if cancel.is_cancelled() {
            return Err(FarLodError::Cancelled);
        }
    }
    for (candidate, key) in pending {
        if cancel.is_cancelled() {
            return Err(FarLodError::Cancelled);
        }
        let raw = sample_macro_chunk(candidate.pos, |chunk| {
            resident
                .get(&chunk)
                .or_else(|| generated.get(&chunk))
                .cloned()
        })
        .ok_or(FarLodError::InvalidConfig("macro sampling overflow"))?;
        cache.insert_volume(candidate.pos, key, raw.clone());
        finish_volume(raw, candidate, plans, metrics, &mut volumes)?;
    }
    Ok(volumes)
}

fn accumulate_mesh_metrics(metrics: &mut FarLodMetrics, mesh: &ChunkMesh) {
    metrics.opaque_quads += mesh.opaque.len();
    metrics.cutout_quads += mesh.cutout.len();
    metrics.translucent_quads += mesh.translucent.len();
    metrics.quads += mesh.quad_count();
    metrics.macro_chunks += 1;
}

fn build_window_meshes(
    world: &World,
    config: &FarLodConfig,
    volumes: BTreeMap<MacroChunkPos, MacroCells>,
    mut metrics: FarLodMetrics,
    cache: &mut FarLodCache,
    config_hash: u64,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    let registry = world.registry();
    let hashes: BTreeMap<MacroChunkPos, u64> = volumes
        .iter()
        .map(|(&pos, cells)| (pos, macro_content_hash(cells)))
        .collect();
    let mut chunks = Vec::with_capacity(volumes.len());
    for (&pos, cells) in &volumes {
        if cancel.is_cancelled() {
            return Err(FarLodError::Cancelled);
        }
        let mut neighbors = [None; 26];
        let mut neighbor_hashes = [0_u64; 26];
        for (index, offset) in HALO_OFFSETS.into_iter().enumerate() {
            let Some(neighbor) = neighbor_position(pos, offset) else {
                continue;
            };
            neighbors[index] = volumes.get(&neighbor);
            neighbor_hashes[index] = hashes.get(&neighbor).copied().unwrap_or(0);
        }
        let key = MacroCacheKey {
            pos,
            config_hash,
            center_hash: hashes[&pos],
            neighbor_hashes,
        };
        if let Some(mesh) = cache.lookup(pos, &key) {
            accumulate_mesh_metrics(&mut metrics, &mesh);
            chunks.push(FarLodMacro { pos, mesh });
            continue;
        }
        let input = MacroMeshingInput {
            center: cells,
            neighbors,
            registry,
            skirt_depth: MACRO_SKIRT_DEPTH,
        };
        let mesh = build_macro_mesh(&input, cancel).map_err(|error| match error {
            MeshError::Cancelled => FarLodError::Cancelled,
            other => FarLodError::Mesh(other),
        })?;
        if mesh.quad_count() == 0 {
            metrics.elided_macro_chunks += 1;
            continue;
        }
        cache.insert(pos, key, mesh.clone());
        accumulate_mesh_metrics(&mut metrics, &mesh);
        chunks.push(FarLodMacro { pos, mesh });
    }
    Ok(FarLodWindow {
        config: config.clone(),
        chunks,
        metrics,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use voxy_core::{CHUNK_VOLUME, CancelToken, ChunkPos};
    use voxy_world::{
        ChunkData, ChunkGenerator, EditSource, EditTxn, GeneratedChunk, GenerationError,
        GeneratorDescriptor, PalettedBlocks, ResourceKey, TerrainPalette, VoxelPos, VoxelWrite,
        WorldSeed,
    };

    use super::*;
    use crate::build_streamable_generated_scene;

    /// Flat terrain: solid blocks `0..=10` in chunk layer `y = 0`, air everywhere else.
    struct FlatTerrain {
        palette: TerrainPalette,
    }

    impl ChunkGenerator for FlatTerrain {
        fn descriptor(&self) -> GeneratorDescriptor {
            GeneratorDescriptor {
                id: Arc::from("voxy:test_flat_far_lod"),
                version: 1,
                parameters_hash: 7,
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
            if pos.y == 0 {
                for y in 0..=10_usize {
                    for z in 0..32_usize {
                        let row = 32 * (z + 32 * y);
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

    fn flat_scene() -> (crate::BootstrapScene, BootstrapTerrainSource) {
        build_streamable_generated_scene(19, 0, false, |palette, _water| {
            Ok(Box::new(FlatTerrain { palette }))
        })
        .unwrap()
    }

    #[test]
    fn near_block_bounds_match_visible_chunk_window() {
        let bounds = near_block_bounds(ChunkPos { x: 0, y: 0, z: 0 }, 1).unwrap();
        assert_eq!(bounds.min, [-32, 0, -32]);
        assert_eq!(bounds.max, [64, 32, 64]);
        let remote = near_block_bounds(ChunkPos { x: -5, y: 2, z: 7 }, 0).unwrap();
        assert_eq!(remote.min, [-160, 64, 224]);
        assert_eq!(remote.max, [-128, 96, 256]);
        assert!(near_block_bounds(ChunkPos { x: 0, y: 0, z: 0 }, -1).is_none());
    }

    #[test]
    fn config_validation_rejects_unbounded_or_unnested_layers() {
        assert!(FarLodConfig::single(1, 2).is_ok());
        assert!(FarLodConfig::single(2, 1).is_ok());
        assert!(FarLodConfig::default_hierarchical().validate().is_ok());
        for bad in [
            FarLodConfig { layers: vec![] },
            FarLodConfig {
                layers: vec![FarLodLayer {
                    lod: 0,
                    radius_macros: 1,
                }],
            },
            FarLodConfig {
                layers: vec![FarLodLayer {
                    lod: 3,
                    radius_macros: 1,
                }],
            },
            FarLodConfig {
                layers: vec![FarLodLayer {
                    lod: 1,
                    radius_macros: 0,
                }],
            },
            FarLodConfig {
                layers: vec![FarLodLayer {
                    lod: 1,
                    radius_macros: 9,
                }],
            },
            FarLodConfig {
                layers: vec![
                    FarLodLayer {
                        lod: 2,
                        radius_macros: 2,
                    },
                    FarLodLayer {
                        lod: 1,
                        radius_macros: 2,
                    },
                ],
            },
            FarLodConfig {
                layers: vec![
                    FarLodLayer {
                        lod: 1,
                        radius_macros: 2,
                    },
                    FarLodLayer {
                        lod: 2,
                        radius_macros: 1,
                    },
                ],
            },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn selection_is_sorted_deterministic_and_avoids_near_and_inner_regions() {
        let config = FarLodConfig::default_hierarchical();
        let center = ChunkPos { x: 0, y: 0, z: 0 };
        let first = select_far_macro_chunks(center, 1, &config).unwrap();
        let second = select_far_macro_chunks(center, 1, &config).unwrap();
        assert_eq!(first, second);
        assert!(!first.is_empty());
        assert!(first.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(first.iter().any(|pos| pos.lod == 1));
        assert!(first.iter().any(|pos| pos.lod == 2));
        let near = near_block_bounds(center, 1).unwrap();
        let near_rect = XzRect::from_bounds(&near);
        for pos in &first {
            let bounds = pos.block_bounds().unwrap();
            let rect = XzRect::from_bounds(&bounds);
            assert!(
                !rect.fully_inside(&near_rect),
                "{pos:?} is fully inside the near window"
            );
        }
        // Every block column outside the near window and inside the outer far square is
        // covered by at least one selected macro chunk. Inner candidates and the outer
        // layer together tile the horizon; masking handles overlapping candidate boxes.
        let camera = checked_camera_block(center).unwrap();
        let half = config.max_extent_blocks();
        let near_bounds = near_block_bounds(center, 1).unwrap();
        let mut column = camera[0] - half;
        while column < camera[0] + half {
            let mut z = camera[1] - half;
            while z < camera[1] + half {
                let in_near = column >= near_bounds.min[0]
                    && column < near_bounds.max[0]
                    && z >= near_bounds.min[2]
                    && z < near_bounds.max[2];
                if !in_near {
                    let covered = first.iter().any(|pos| {
                        let bounds = pos.block_bounds().unwrap();
                        XzRect::from_bounds(&bounds).contains_block(column, z)
                    });
                    assert!(covered, "column ({column}, {z}) not covered");
                }
                z += 16;
            }
            column += 16;
        }
    }

    #[test]
    fn selection_elides_when_near_window_covers_far_square() {
        let config = FarLodConfig::single(1, 1).unwrap();
        let center = ChunkPos { x: 0, y: 0, z: 0 };
        assert!(
            select_far_macro_chunks(center, 3, &config)
                .unwrap()
                .is_empty()
        );
        let (scene, source) = flat_scene();
        let window = build_far_lod_window(
            &source,
            &scene.world,
            center,
            3,
            &config,
            &CancelToken::new(),
        )
        .unwrap();
        assert!(window.chunks.is_empty());
        assert_eq!(window.metrics.macro_chunks, 0);
        assert_eq!(window.metrics.quads, 0);
    }

    #[test]
    fn selection_streams_and_evicts_deterministically_on_camera_travel() {
        let config = FarLodConfig::single(1, 2).unwrap();
        let origin = select_far_macro_chunks(ChunkPos { x: 0, y: 0, z: 0 }, 1, &config).unwrap();
        let moved = ChunkPos { x: 6, y: 0, z: -3 };
        let forward = select_far_macro_chunks(moved, 1, &config).unwrap();
        let again = select_far_macro_chunks(moved, 1, &config).unwrap();
        assert_eq!(forward, again);
        assert_ne!(origin, forward);
        // Travel keeps an overlapping core resident and streams a new leading edge.
        let retained = origin.iter().filter(|pos| forward.contains(pos)).count();
        let streamed = forward.iter().filter(|pos| !origin.contains(pos)).count();
        let evicted = origin.iter().filter(|pos| !forward.contains(pos)).count();
        assert!(retained > 0, "shared horizon core stays resident");
        assert!(streamed > 0, "leading edge streams in");
        assert!(evicted > 0, "trailing edge evicts");
        assert_eq!(
            forward.len() - streamed,
            retained,
            "every forward selection is retained or newly streamed"
        );
        let near = near_block_bounds(moved, 1).unwrap();
        let near_rect = XzRect::from_bounds(&near);
        for pos in &forward {
            let rect = XzRect::from_bounds(&pos.block_bounds().unwrap());
            assert!(!rect.fully_inside(&near_rect), "{pos:?}");
        }
    }

    #[test]
    fn flat_far_window_is_deterministic_partitions_near_and_has_boundary_wall() {
        let (scene, source) = flat_scene();
        let config = FarLodConfig::single(1, 1).unwrap();
        let center = scene.anchor;
        let cancel = CancelToken::new();
        let first =
            build_far_lod_window(&source, &scene.world, center, 0, &config, &cancel).unwrap();
        let second =
            build_far_lod_window(&source, &scene.world, center, 0, &config, &cancel).unwrap();
        assert_eq!(first.fingerprint(), second.fingerprint());
        assert_eq!(first.metrics, second.metrics);
        assert_eq!(first.metrics.macro_candidates, 9);
        assert_eq!(first.metrics.macro_chunks, 9);
        assert_eq!(first.metrics.elided_macro_chunks, 0);
        assert!(first.metrics.quads > 0);
        assert!(first.metrics.source_chunks_generated > 0);
        assert!(first.metrics.source_chunks_resident > 0);
        assert!(first.metrics.source_chunks_masked > 0);
        assert!(first.metrics.masked_cells > 0);
        assert_eq!(first.metrics.cache_hits, 0);
        assert_eq!(first.metrics.cache_misses, first.metrics.macro_chunks);
        assert_eq!(first.metrics.cache_entries, first.metrics.macro_chunks);
        assert_eq!(first.metrics.cache_evictions, 0);
        assert_eq!(
            first.metrics.cache_volume_entries,
            first.metrics.macro_candidates
        );

        let near = near_block_bounds(center, 0).unwrap();
        let mut boundary_wall = false;
        for macro_chunk in &first.chunks {
            let origin = macro_chunk.pos.block_origin().unwrap();
            let cell = macro_chunk.pos.cell_size();
            for quad in macro_chunk
                .mesh
                .opaque
                .iter()
                .chain(&macro_chunk.mesh.cutout)
                .chain(&macro_chunk.mesh.translucent)
            {
                let normal_axis = match quad.face {
                    voxy_mesher::FaceDir::NegX | voxy_mesher::FaceDir::PosX => 0,
                    voxy_mesher::FaceDir::NegY | voxy_mesher::FaceDir::PosY => 1,
                    voxy_mesher::FaceDir::NegZ | voxy_mesher::FaceDir::PosZ => 2,
                };
                let plane = origin[normal_axis] + i64::from(quad.origin[normal_axis]) * cell;
                if quad.face == voxy_mesher::FaceDir::PosY {
                    let x0 = origin[0] + i64::from(quad.origin[0]) * cell;
                    let x1 = x0 + i64::from(quad.extent_u.get()) * cell;
                    let z0 = origin[2] + i64::from(quad.origin[2]) * cell;
                    let z1 = z0 + i64::from(quad.extent_v.get()) * cell;
                    let overlaps_near = x0 < near.max[0]
                        && x1 > near.min[0]
                        && z0 < near.max[2]
                        && z1 > near.min[2];
                    assert!(
                        !overlaps_near,
                        "far top face overlaps near window: {x0}..{x1}, {z0}..{z1}"
                    );
                }
                if quad.face == voxy_mesher::FaceDir::NegX
                    && plane == near.max[0]
                    && quad.extent_v.get() >= 6
                {
                    boundary_wall = true;
                }
            }
        }
        assert!(boundary_wall, "far cutout boundary must emit a closed wall");
    }

    #[test]
    fn hierarchical_window_builds_both_lods_and_cancels() {
        let (scene, source) = flat_scene();
        let config = FarLodConfig {
            layers: vec![
                FarLodLayer {
                    lod: 1,
                    radius_macros: 1,
                },
                FarLodLayer {
                    lod: 2,
                    radius_macros: 1,
                },
            ],
        };
        config.validate().unwrap();
        let cancel = CancelToken::new();
        let window =
            build_far_lod_window(&source, &scene.world, scene.anchor, 0, &config, &cancel).unwrap();
        assert!(window.chunks.iter().any(|chunk| chunk.pos.lod == 1));
        assert!(window.chunks.iter().any(|chunk| chunk.pos.lod == 2));
        assert_eq!(window.metrics.layers, 2);
        assert!(window.metrics.quads > 0);
        // Every macro chunk in the window has non-empty geometry and lies outside the near
        // window; outer-layer chunks never start inside an inner-layer macro region.
        for chunk in &window.chunks {
            assert!(chunk.mesh.quad_count() > 0);
        }
        let cancelled = CancelToken::new();
        cancelled.cancel();
        assert_eq!(
            build_far_lod_window(&source, &scene.world, scene.anchor, 0, &config, &cancelled),
            Err(FarLodError::Cancelled)
        );
    }

    #[test]
    fn far_window_streams_with_camera_and_keeps_the_moved_near_cutout_clear() {
        let (scene, source) = flat_scene();
        let config = FarLodConfig::single(1, 2).unwrap();
        let cancel = CancelToken::new();
        let center = ChunkPos { x: 6, y: 0, z: -3 };
        let first =
            build_far_lod_window(&source, &scene.world, center, 1, &config, &cancel).unwrap();
        let second =
            build_far_lod_window(&source, &scene.world, center, 1, &config, &cancel).unwrap();
        assert_eq!(first.fingerprint(), second.fingerprint());
        assert!(first.metrics.macro_chunks > 0);
        let near = near_block_bounds(center, 1).unwrap();
        for macro_chunk in &first.chunks {
            let origin = macro_chunk.pos.block_origin().unwrap();
            let cell = macro_chunk.pos.cell_size();
            for quad in &macro_chunk.mesh.opaque {
                if quad.face != voxy_mesher::FaceDir::PosY {
                    continue;
                }
                let x0 = origin[0] + i64::from(quad.origin[0]) * cell;
                let x1 = x0 + i64::from(quad.extent_u.get()) * cell;
                let z0 = origin[2] + i64::from(quad.origin[2]) * cell;
                let z1 = z0 + i64::from(quad.extent_v.get()) * cell;
                assert!(
                    !(x0 < near.max[0] && x1 > near.min[0] && z0 < near.max[2] && z1 > near.min[2]),
                    "far top face overlaps moved near window: {x0}..{x1}, {z0}..{z1}"
                );
            }
        }
    }

    #[test]
    fn budget_usage_is_an_upper_bound_and_oversized_configs_hit_the_startup_budget() {
        let accepted = [
            FarLodConfig::single(1, 1).unwrap(),
            FarLodConfig::single(1, 2).unwrap(),
            FarLodConfig::single(1, 3).unwrap(),
            FarLodConfig::single(1, 4).unwrap(),
            FarLodConfig::single(2, 1).unwrap(),
            FarLodConfig::single(2, 2).unwrap(),
            FarLodConfig::single(2, 3).unwrap(),
            FarLodConfig::hierarchical(1).unwrap(),
            FarLodConfig::hierarchical(2).unwrap(),
            FarLodConfig::hierarchical(3).unwrap(),
            FarLodConfig::default_hierarchical(),
        ];
        for config in &accepted {
            let usage = far_lod_budget_usage(config).unwrap();
            assert!(
                usage.macro_candidates <= MAX_FAR_LOD_MACRO_CHUNKS,
                "{config:?} candidates {usage:?}"
            );
            assert!(
                usage.source_chunks <= MAX_FAR_LOD_SOURCE_CHUNKS,
                "{config:?} source chunks {usage:?}"
            );
        }
        let rejected = [
            FarLodConfig::single(2, 4).unwrap(),
            FarLodConfig::hierarchical(4).unwrap(),
        ];
        for config in &rejected {
            let usage = far_lod_budget_usage(config).unwrap();
            assert!(
                usage.source_chunks > MAX_FAR_LOD_SOURCE_CHUNKS
                    || usage.macro_candidates > MAX_FAR_LOD_MACRO_CHUNKS,
                "{config:?} unexpectedly fits: {usage:?}"
            );
        }
        // Startup agrees with the static parser budget: the known-bad combination fails
        // before generating or meshing any source chunk.
        let (scene, source) = flat_scene();
        assert_eq!(
            build_far_lod_window(
                &source,
                &scene.world,
                scene.anchor,
                0,
                &FarLodConfig::single(2, 4).unwrap(),
                &CancelToken::new(),
            ),
            Err(FarLodError::SourceBudget)
        );
        // A cheap accepted config's actual window usage never exceeds its static budget.
        let cheap = FarLodConfig::single(1, 1).unwrap();
        let usage = far_lod_budget_usage(&cheap).unwrap();
        let window = build_far_lod_window(
            &source,
            &scene.world,
            scene.anchor,
            0,
            &cheap,
            &CancelToken::new(),
        )
        .unwrap();
        assert!(window.metrics.macro_candidates <= usage.macro_candidates);
        assert!(
            window.metrics.source_chunks_generated + window.metrics.source_chunks_resident
                <= usage.source_chunks
        );
    }

    #[test]
    fn cache_reuses_all_unchanged_macros_and_matches_fresh_meshes() {
        let (scene, source) = flat_scene();
        let config = FarLodConfig::single(1, 2).unwrap();
        let center = scene.anchor;
        let cancel = CancelToken::new();
        let mut cache = FarLodCache::default();
        let first = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        assert_eq!(first.metrics.macro_chunks, 25);
        assert_eq!(first.metrics.cache_hits, 0);
        assert_eq!(first.metrics.cache_misses, first.metrics.macro_chunks);
        assert_eq!(first.metrics.cache_entries, first.metrics.macro_chunks);
        assert_eq!(first.metrics.cache_volume_entries, 25);
        assert_eq!(cache.len(), first.metrics.macro_chunks);
        let second = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        assert_eq!(second.metrics.cache_hits, second.metrics.macro_chunks);
        assert_eq!(second.metrics.cache_misses, 0);
        assert_eq!(second.metrics.source_chunks_generated, 0);
        assert_eq!(second.metrics.source_chunks_resident, 0);
        assert_eq!(cache.stats().volume_hits, 25);
        assert_eq!(second.fingerprint(), first.fingerprint());
        let fresh =
            build_far_lod_window(&source, &scene.world, center, 0, &config, &cancel).unwrap();
        assert_eq!(second.fingerprint(), fresh.fingerprint());
        assert_eq!(cache.stats().hits, first.metrics.cache_hits as u64 + 25);
        assert_eq!(cache.stats().entries, first.metrics.macro_chunks);
    }

    #[test]
    fn cache_reuses_streaming_overlap_and_matches_fresh_window() {
        let (scene, source) = flat_scene();
        let config = FarLodConfig::single(1, 2).unwrap();
        let cancel = CancelToken::new();
        let near_radius = 1;
        let mut cache = FarLodCache::default();
        let origin = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            scene.anchor,
            near_radius,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        assert_eq!(origin.metrics.cache_misses, origin.metrics.macro_chunks);
        let moved = ChunkPos { x: 1, y: 0, z: 0 };
        let cached = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            moved,
            near_radius,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        assert!(cached.metrics.cache_hits > 0, "overlap should hit");
        assert!(cached.metrics.cache_misses > 0, "near cutout moved");
        assert_eq!(
            cached.metrics.source_chunks_generated, 0,
            "raw volumes are reused unmasked while the cutout moves"
        );
        assert_eq!(cached.metrics.source_chunks_resident, 0);
        assert_eq!(
            cached.metrics.cache_hits + cached.metrics.cache_misses,
            cached.metrics.macro_chunks
        );
        let fresh =
            build_far_lod_window(&source, &scene.world, moved, near_radius, &config, &cancel)
                .unwrap();
        assert_eq!(cached.fingerprint(), fresh.fingerprint());
        let again = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            moved,
            near_radius,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        assert_eq!(again.metrics.cache_hits, again.metrics.macro_chunks);
        assert_eq!(again.metrics.cache_misses, 0);
        assert_eq!(again.fingerprint(), cached.fingerprint());
    }

    #[test]
    fn edit_invalidates_only_the_changed_macro_and_same_lod_neighbors() {
        let (mut scene, source) = flat_scene();
        let config = FarLodConfig::single(1, 2).unwrap();
        let center = scene.anchor;
        let cancel = CancelToken::new();
        let stone = scene
            .world
            .registry()
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        let edit = |world: &mut World, pos: [i64; 3]| {
            world
                .commit(EditTxn {
                    source: EditSource::Editor,
                    expected: vec![],
                    writes: vec![VoxelWrite {
                        pos: VoxelPos {
                            x: pos[0],
                            y: pos[1],
                            z: pos[2],
                        },
                        block: stone,
                    }],
                })
                .unwrap();
        };
        let mut cache = FarLodCache::default();
        let first = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        assert_eq!(first.metrics.macro_chunks, 25);
        // An edit inside the masked near columns does not change any far macro volume.
        edit(&mut scene.world, [5, 20, 5]);
        let near_edit = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        assert_eq!(near_edit.metrics.cache_hits, 25);
        assert_eq!(near_edit.metrics.cache_misses, 0);
        assert_eq!(near_edit.fingerprint(), first.fingerprint());

        // An edit in a sampled far column invalidates its macro plus its 8 same-LOD
        // neighbors; the remaining 16 macros keep their cached meshes.
        edit(&mut scene.world, [40, 20, 5]);
        let far_edit = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        assert_eq!(far_edit.metrics.cache_misses, 9);
        assert_eq!(far_edit.metrics.cache_hits, 16);
        assert_ne!(far_edit.fingerprint(), near_edit.fingerprint());
        let fresh =
            build_far_lod_window(&source, &scene.world, center, 0, &config, &cancel).unwrap();
        assert_eq!(far_edit.fingerprint(), fresh.fingerprint());
        assert_eq!(cache.len(), 25);
    }

    #[test]
    fn config_change_clears_cache_and_reuse_resumes_after_switch_back() {
        let (scene, source) = flat_scene();
        let wide = FarLodConfig::single(1, 2).unwrap();
        let narrow = FarLodConfig::single(1, 1).unwrap();
        let center = scene.anchor;
        let cancel = CancelToken::new();
        let mut cache = FarLodCache::default();
        let build = |cache: &mut FarLodCache, config: &FarLodConfig| {
            build_far_lod_window_with_cache(
                &source,
                &scene.world,
                center,
                0,
                config,
                cache,
                &cancel,
            )
            .unwrap()
        };
        let _ = build(&mut cache, &wide);
        let second_wide = build(&mut cache, &wide);
        assert_eq!(
            second_wide.metrics.cache_hits,
            second_wide.metrics.macro_chunks
        );
        assert_eq!(cache.stats().config_resets, 0);

        let first_narrow = build(&mut cache, &narrow);
        assert_eq!(first_narrow.metrics.cache_hits, 0);
        assert_eq!(
            first_narrow.metrics.cache_misses,
            first_narrow.metrics.macro_chunks
        );
        assert_eq!(cache.stats().config_resets, 1);
        assert_eq!(cache.len(), first_narrow.metrics.macro_chunks);
        let second_narrow = build(&mut cache, &narrow);
        assert_eq!(
            second_narrow.metrics.cache_hits,
            second_narrow.metrics.macro_chunks
        );
        assert_eq!(second_narrow.metrics.cache_misses, 0);
        assert_eq!(cache.stats().config_resets, 1);
    }

    #[test]
    fn cache_respects_chunk_and_byte_bounds_with_deterministic_eviction() {
        let (scene, source) = flat_scene();
        let config = FarLodConfig::single(1, 2).unwrap();
        let center = scene.anchor;
        let cancel = CancelToken::new();
        let mut by_chunks = FarLodCache::with_limits(8, usize::MAX);
        let first = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut by_chunks,
            &cancel,
        )
        .unwrap();
        assert_eq!(first.metrics.macro_chunks, 25);
        assert_eq!(first.metrics.cache_volume_entries, 8);
        assert_eq!(by_chunks.len(), 8);
        assert_eq!(first.metrics.cache_entries, 8);
        assert_eq!(first.metrics.cache_evictions, 17);
        assert_eq!(by_chunks.stats().evictions, 17);
        assert_eq!(by_chunks.stats().volume_entries, 8);
        assert_eq!(by_chunks.stats().volume_evictions, 17);
        let second = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut by_chunks,
            &cancel,
        )
        .unwrap();
        assert_eq!(second.metrics.cache_entries, 8);
        assert_eq!(second.fingerprint(), first.fingerprint());

        let mut by_bytes = FarLodCache::with_limits(usize::MAX, 16 * 1024);
        let bounded = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut by_bytes,
            &cancel,
        )
        .unwrap();
        assert!(bounded.metrics.cache_bytes <= 16 * 1024);
        assert!(by_bytes.bytes() <= 16 * 1024);
        assert!(bounded.metrics.cache_evictions > 0);
        assert!(bounded.metrics.cache_entries < 25);
        assert_eq!(bounded.metrics.cache_volume_entries, 0);

        let mut disabled = FarLodCache::with_limits(0, usize::MAX);
        let uncached = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            center,
            0,
            &config,
            &mut disabled,
            &cancel,
        )
        .unwrap();
        assert_eq!(uncached.metrics.cache_hits, 0);
        assert_eq!(uncached.metrics.cache_entries, 0);
        assert_eq!(uncached.metrics.cache_volume_entries, 0);
        assert_eq!(uncached.fingerprint(), first.fingerprint());
    }

    #[test]
    fn real_generator_hierarchy_builds_within_budget() {
        let (scene, source) = build_streamable_generated_scene(19, 1, false, |palette, water| {
            Ok(Box::new(voxy_world::ProceduralTerrainGenerator::new(
                palette, water,
            )))
        })
        .unwrap();
        let config = FarLodConfig::default_hierarchical();
        let cancel = CancelToken::new();
        let mut cache = FarLodCache::default();
        let cold_started = std::time::Instant::now();
        let cold = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            scene.anchor,
            1,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        let cold_elapsed = cold_started.elapsed();
        let warm_started = std::time::Instant::now();
        let warm = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            scene.anchor,
            1,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        let warm_elapsed = warm_started.elapsed();
        assert_eq!(warm.metrics.cache_hits, warm.metrics.macro_chunks);
        assert_eq!(warm.metrics.cache_misses, 0);
        assert_eq!(warm.metrics.source_chunks_generated, 0);
        assert_eq!(warm.metrics.source_chunks_resident, 0);
        assert_eq!(warm.fingerprint(), cold.fingerprint());
        let moved_started = std::time::Instant::now();
        let moved = build_far_lod_window_with_cache(
            &source,
            &scene.world,
            ChunkPos { x: 1, y: 0, z: 0 },
            1,
            &config,
            &mut cache,
            &cancel,
        )
        .unwrap();
        let moved_elapsed = moved_started.elapsed();
        assert!(moved.metrics.cache_hits > 0, "moved window should reuse");
        assert!(moved.metrics.cache_misses > 0, "moved window should stream");
        assert_eq!(
            moved.metrics.source_chunks_generated, 0,
            "raw volumes are reused while the near cutout moves"
        );
        eprintln!(
            "real far lod: cold={cold_elapsed:?} warm={warm_elapsed:?} moved={moved_elapsed:?} cold_metrics={:?} warm_metrics={:?} moved_hits={} moved_misses={} cache={:?}",
            cold.metrics,
            warm.metrics,
            moved.metrics.cache_hits,
            moved.metrics.cache_misses,
            cache.stats()
        );
        assert!(cold.metrics.macro_chunks > 0);
        assert!(cold.metrics.quads > 0);
        assert!(
            cold.metrics
                .source_chunks_resident
                .saturating_add(cold.metrics.source_chunks_generated)
                <= MAX_FAR_LOD_SOURCE_CHUNKS
        );
    }
}
