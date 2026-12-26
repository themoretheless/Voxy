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
//!   determined by `(center, near_radius, near_layers, config)`. Layered selection
//!   (`*_layered` APIs) covers `center.y .. center.y + near_layers` vertical near chunk
//!   layers; the default paths use `near_layers = 1`.
//! * The near window owns its horizontal block columns. Far cells whose horizontal block
//!   footprint lies inside the near window — or inside an inner LOD layer — are masked to
//!   air before meshing. This partitions the world without overlap: near chunks and far
//!   macro chunks never render the same column. The macro mesher receives each candidate's
//!   cutout bitmask and emits stitching curtains on every stitched macro boundary side and
//!   on top-exposed cutout edges, replacing the regular top wall faces (no gaps, no
//!   duplicates): inner/outer LOD seams and the near/far cutout are explicitly stitched
//!   whether the inner surface is above or below the outer macro surface.
//! * **Height assumption:** terrain in the near window's columns must fit within the
//!   visible vertical window `center.y * 32 .. (center.y + near_layers) * 32` (e.g. 2 near
//!   layers = blocks 0..64, 4 layers = 0..128). The near window owns full-height cutout
//!   columns over the selected macro Y range: terrain above the near window inside those
//!   columns is absent from the near chunks and masked out of the far candidates, so it
//!   is not rendered anywhere (a sky gap). Use enough `--terrain-layers` for the tallest
//!   terrain in the near columns; far-only terrain outside the near columns is unaffected.
//! * Macro chunks are sampled from resident world chunks and, where the far ring extends
//!   past residency, from the retained generator (`BootstrapTerrainSource`). Source chunks
//!   are deduplicated across layers and bounded by [`MAX_FAR_LOD_SOURCE_CHUNKS`]. Empty
//!   macro volumes are elided; the remaining ones are greedy-meshed with skirts and
//!   neighbor culling.
//! * [`FarLodCache`] keeps bounded, cross-window raw macro volumes (unmasked) and far
//!   macro meshes keyed by macro position/LOD, context/config/source fingerprint, source
//!   chunk identities, cutout and content fingerprints, and same-LOD neighbor content.
//!   Rebuilding the same window reuses every unchanged volume and mesh; camera travel
//!   reuses unchanged volumes and re-masks the moved cutout without regenerating source
//!   chunks; edits/source changes invalidate the affected macro and its same-LOD
//!   neighbors; configuration/source/epoch changes clear the cache; LRU eviction bounds
//!   chunk count and byte size. Cache reuse is mesh-exact: a cached window has the same
//!   [`FarLodWindow::fingerprint`] as an uncached build of the same inputs.
//! * [`refresh_far_lod_after_edits`] rebuilds the far layer for the current window through
//!   the shared cache so streaming can upload edited far macros without re-deriving the
//!   near window.
//!
//! Lighting/translucency policy is documented at the renderer: far meshes preserve the
//! opaque/cutout/translucent layers and materials of the coarse volume. Round 27 adds a
//! coarse per-quad light field (`macro_light.rs`): sky/block light transported from derived
//! chunk `LightVolume` nibbles where available (else column-top openness + emissive splat)
//! and a bounded coarse macro horizon/occupancy sun-shadow march; no per-voxel rays or
//! per-voxel light volume are sampled.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use voxy_core::{CHUNK_EDGE, CancelToken, ChunkPos};
use voxy_lighting::LightVolume;
use voxy_mesher::{ChunkMesh, HALO_OFFSETS, MacroMeshingInput, MeshError, build_macro_mesh};
use voxy_world::{
    BlockBounds, ChunkData, GenerationError, MACRO_MASK_WORDS, MACRO_SKIRT_DEPTH, MAX_MACRO_LOD,
    MIN_MACRO_LOD, MacroCellMask, MacroCells, MacroChunkPos, VoxelView, World,
    clear_masked_macro_cells, macro_cells_are_empty, mark_macro_cells, sample_macro_chunk,
};

use crate::BootstrapTerrainSource;

mod cache;
mod macro_light;
use cache::{
    ChunkIdentity, MacroCacheKey, MacroVolumeKey, cache_context_fingerprint,
    collect_chunk_identities, config_fingerprint, macro_content_hash, macro_mask_hash,
    volume_source_key,
};
pub use cache::{FarLodCache, FarLodCacheStats};
pub use macro_light::FarQuadLight;

/// Largest supported far-layer radius in macro chunks.
pub const MAX_FAR_LOD_RADIUS: i32 = 4;
/// Maximum number of hierarchical LOD layers in one window.
pub const MAX_FAR_LOD_LAYERS: usize = 2;
/// Maximum number of selected macro candidates per window.
pub const MAX_FAR_LOD_MACRO_CHUNKS: usize = 256;
/// Maximum number of unique canonical source chunks sampled per window.
pub const MAX_FAR_LOD_SOURCE_CHUNKS: usize = 4096;
/// Largest supported near vertical chunk-layer span for layered far cutout selection.
///
/// This is the structural ceiling only: every layered build must still satisfy the
/// window budgets. Because the candidate set and source chunk set grow with the near
/// layer span, use [`far_lod_budget_usage_layered`] or
/// [`FarLodConfig::validate_for_near_layers`] to check a concrete layer count before
/// building; the default `near_layers = 1` path used by the CLI parser stays unchanged.
pub const MAX_NEAR_VERTICAL_LAYERS: i32 = 16;
/// Default near radius for [`FarLodConfig::default_hierarchical`] helpers.
pub const DEFAULT_FAR_LOD_NEAR_RADIUS: i32 = 2;
/// Default maximum number of cached macro meshes retained across far-LOD windows.
pub const DEFAULT_FAR_LOD_CACHE_CHUNKS: usize = 192;
/// Default maximum estimated byte size of cached macro meshes.
pub const DEFAULT_FAR_LOD_CACHE_BYTES: usize = 16 * 1024 * 1024;
/// Cache key schema version; bump when mesh semantics or key contents change.
///
/// Bumped to 2 for stitching skirts and cutout-mask-keyed meshes (round 19); the cache is
/// in-memory per session, so this only guards future persistent/format reuse.
pub(super) const FAR_LOD_CACHE_SCHEMA: u64 = 2;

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
    /// [`FarLodError::MacroBudget`]. This single-layer form assumes `near_layers = 1`;
    /// layered near windows must use [`Self::budget_usage_layered`].
    ///
    /// # Errors
    /// Rejects invalid configurations, radii, or coordinate overflow.
    pub fn budget_usage(&self) -> Result<FarLodBudgetUsage, FarLodError> {
        far_lod_budget_usage(self)
    }

    /// Worst-case budget usage for a near window spanning `near_layers` vertical chunk
    /// layers (`1..=16`), evaluated with the smallest near cutout (`near_radius = 0`).
    ///
    /// The candidate and source-chunk sets grow monotonically with `near_layers` for all
    /// supported layer configurations, so a window within this budget at `near_radius = 0`
    /// cannot exceed [`MAX_FAR_LOD_MACRO_CHUNKS`] or [`MAX_FAR_LOD_SOURCE_CHUNKS`] for any
    /// larger near radius (which masks/skips more). Layered builds also enforce the actual
    /// budget at runtime, so a window with a large near radius can still fit when this
    /// worst-case bound exceeds the limits.
    ///
    /// # Errors
    /// Rejects invalid configurations, layer counts outside `1..=16`, or overflow.
    pub fn budget_usage_layered(&self, near_layers: i32) -> Result<FarLodBudgetUsage, FarLodError> {
        far_lod_budget_usage_layered(self, near_layers)
    }

    /// Validates structure and worst-case layered budgets for `near_layers`.
    ///
    /// Returns [`FarLodError::InvalidConfig`] for unsupported LOD/radius/layer counts,
    /// [`FarLodError::MacroBudget`] when candidates exceed
    /// [`MAX_FAR_LOD_MACRO_CHUNKS`], or [`FarLodError::SourceBudget`] when source chunks
    /// exceed [`MAX_FAR_LOD_SOURCE_CHUNKS`].
    ///
    /// # Errors
    /// As above.
    pub fn validate_for_near_layers(&self, near_layers: i32) -> Result<(), FarLodError> {
        self.validate()?;
        self.budget_usage_layered(near_layers)?.check()
    }

    /// Largest supported near layer span in `1..=16` whose worst-case layered budget fits
    /// both limits; `0` means even `near_layers = 1` exceeds a budget for this config.
    ///
    /// Use [`Self::validate_for_near_layers`] for an exact layer count; a larger near
    /// radius can still fit because runtime builds check actual masked usage.
    ///
    /// # Errors
    /// Rejects invalid configurations or overflow.
    pub fn max_near_layers_within_budget(&self) -> Result<i32, FarLodError> {
        let mut best = 0;
        for near_layers in 1..=MAX_NEAR_VERTICAL_LAYERS {
            if self.budget_usage_layered(near_layers)?.within_limits() {
                best = near_layers;
            }
        }
        Ok(best)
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

impl FarLodBudgetUsage {
    /// Returns true when both values fit the window budgets.
    #[must_use]
    pub const fn within_limits(self) -> bool {
        self.macro_candidates <= MAX_FAR_LOD_MACRO_CHUNKS
            && self.source_chunks <= MAX_FAR_LOD_SOURCE_CHUNKS
    }

    /// Returns the budget error for the first exceeded limit (candidates, then sources).
    ///
    /// # Errors
    /// Returns [`FarLodError::MacroBudget`] or [`FarLodError::SourceBudget`].
    pub const fn check(self) -> Result<(), FarLodError> {
        if self.macro_candidates > MAX_FAR_LOD_MACRO_CHUNKS {
            return Err(FarLodError::MacroBudget);
        }
        if self.source_chunks > MAX_FAR_LOD_SOURCE_CHUNKS {
            return Err(FarLodError::SourceBudget);
        }
        Ok(())
    }
}

/// One meshed far macro chunk. `mesh` quad coordinates are coarse macro cells; multiply by
/// [`MacroChunkPos::cell_size`] and add the macro world origin to obtain blocks.
#[derive(Clone, Debug, PartialEq)]
pub struct FarLodMacro {
    pub pos: MacroChunkPos,
    pub mesh: ChunkMesh,
    /// One coarse `(sky, block, sun)` light sample per mesh quad (opaque, cutout,
    /// translucent order). Empty for manual/legacy macros: the renderer then sends the
    /// no-light sentinel and the shader keeps its exact pre-round-27 formulas.
    pub quad_light: Vec<FarQuadLight>,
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
    /// Far quads carrying a coarse light sample (`quad_light.len()`).
    pub light_quads: usize,
    /// Far quads occluded in the bounded coarse sun/horizon march.
    pub sun_occluded_quads: usize,
    /// Far quads with non-zero coarse warm block light.
    pub block_lit_quads: usize,
    /// Far quads whose coarse sky sample is open (>=200/255), including transported light.
    pub sky_open_quads: usize,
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
            mix(macro_chunk.quad_light.len() as u64);
            for light in &macro_chunk.quad_light {
                mix(u64::from(light.encode()));
            }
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

/// Returns true when any edited canonical chunk lies outside the near cutout columns, so
/// its content can reach far macro volumes.
///
/// Edits fully inside the near window's horizontal cutout columns only change masked
/// cells: the raw volume cache may re-sample, but masked content and far geometry stay
/// identical. Streaming workers use this to skip far refreshes for pure near-window edits.
#[must_use]
pub fn far_lod_chunk_edits_affect_far(
    center: ChunkPos,
    near_radius: i32,
    edited_chunks: &[ChunkPos],
) -> bool {
    let Some(near) = near_block_bounds(center, near_radius) else {
        return true;
    };
    edited_chunks.iter().any(|chunk| {
        let (Some(x0), Some(z0)) = (
            chunk.x.checked_mul(CHUNK_EDGE),
            chunk.z.checked_mul(CHUNK_EDGE),
        ) else {
            return true;
        };
        let (Some(x1), Some(z1)) = (x0.checked_add(CHUNK_EDGE), z0.checked_add(CHUNK_EDGE)) else {
            return true;
        };
        !(x0 >= near.min[0] && x1 <= near.max[0] && z0 >= near.min[2] && z1 <= near.max[2])
    })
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
    near_layers: i32,
    config: &FarLodConfig,
) -> Result<Vec<LayerPlan>, FarLodError> {
    config.validate()?;
    if !(1..=MAX_NEAR_VERTICAL_LAYERS).contains(&near_layers) {
        return Err(FarLodError::InvalidConfig(
            "near vertical layers must be 1..=16 chunk layers",
        ));
    }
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
        let near_span = i64::from(near_layers)
            .checked_mul(CHUNK_EDGE)
            .ok_or(FarLodError::InvalidConfig("near vertical range overflow"))?;
        let y_min = layer_chunk_y.div_euclid(edge);
        let y_max = layer_chunk_y
            .checked_add(near_span - 1)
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
    select_far_macro_chunks_layered(center, near_radius, 1, config)
}

/// Deterministically selects far macro candidates for a near window spanning
/// `near_layers` vertical chunk layers (`center.y .. center.y + near_layers`).
///
/// The horizontal near cutout remains the full near block column range; only the selected
/// macro Y range grows to cover every near layer (e.g. one 64-block LOD1 macro covers
/// two 32-block near layers; taller windows select additional macro Y layers). With
/// `near_layers = 1` this is identical to [`select_far_macro_chunks`].
/// Selection itself is pure; layered callers should pre-check worst-case budgets with
/// [`far_lod_budget_usage_layered`] or [`FarLodConfig::validate_for_near_layers`].
///
/// # Errors
/// Rejects invalid configurations, radii, layer counts, or coordinate overflow.
pub fn select_far_macro_chunks_layered(
    center: ChunkPos,
    near_radius: i32,
    near_layers: i32,
    config: &FarLodConfig,
) -> Result<Vec<MacroChunkPos>, FarLodError> {
    let plans = plan_layers(center, near_radius, near_layers, config)?;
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

#[derive(Clone, Debug)]
struct CandidatePlan {
    pos: MacroChunkPos,
    chunks: Vec<ChunkPos>,
    cutout: MacroCellMask,
    cutout_hash: u64,
}

#[derive(Clone, Debug)]
struct MaskedVolume {
    cells: MacroCells,
    cutout: MacroCellMask,
    cutout_hash: u64,
}

/// Builds the full-height cutout bitmask for one macro candidate from its exclusion rects.
fn candidate_cutout(
    pos: MacroChunkPos,
    exclusions: &[XzRect],
) -> Result<(MacroCellMask, u64), FarLodError> {
    let bounds = pos
        .block_bounds()
        .ok_or(FarLodError::InvalidConfig("macro bounds overflow"))?;
    let mut cutout: MacroCellMask = [0; MACRO_MASK_WORDS];
    for rect in exclusions {
        let Some(column) = BlockBounds::new(
            [rect.min[0], bounds.min[1], rect.min[1]],
            [rect.max[0], bounds.max[1], rect.max[1]],
        ) else {
            continue;
        };
        mark_macro_cells(pos, &column, &mut cutout);
    }
    let hash = macro_mask_hash(&cutout);
    Ok((cutout, hash))
}

/// Worst-case source-chunk and candidate usage for a configuration.
///
/// Counts every constituent canonical chunk of every selected macro candidate because raw
/// macro volumes are cached unmasked and a cold build samples all of them. Evaluated at
/// `near_radius = 0` (center `(0, 0, 0)`), which selects the largest candidate set; larger
/// near windows only reduce candidates, so a configuration within budget here cannot fail
/// with [`FarLodError::SourceBudget`] or [`FarLodError::MacroBudget`] during
/// [`build_far_lod_window`]. CLI parsers use this to reject configurations up front for
/// the default single-layer near window (`near_layers = 1`).
///
/// This is equivalent to `far_lod_budget_usage_layered(config, 1)`.
///
/// # Errors
/// Rejects invalid configurations, radii, or coordinate overflow.
pub fn far_lod_budget_usage(config: &FarLodConfig) -> Result<FarLodBudgetUsage, FarLodError> {
    far_lod_budget_usage_layered(config, 1)
}

/// Worst-case source-chunk and candidate usage for a near window spanning `near_layers`
/// vertical chunk layers (`1..=16`).
///
/// Evaluated at `near_radius = 0` and `center = (0, 0, 0)`, the least-masked case; larger
/// near radii can only reduce actual usage. For layered builds the candidate set and
/// source-chunk set grow with `near_layers` (e.g. default `hierarchical(2)`: `near_layers
/// = 8` uses 150 candidates / 3200 source chunks, `near_layers = 9` needs 4800 source
/// chunks, `near_layers = 12` needs 225 / 4800 and `near_layers = 16` needs 300 / 6400),
/// so the single-layer budget is not an upper bound for layered windows.
///
/// # Errors
/// Rejects invalid configurations, layer counts outside `1..=16`, or overflow.
pub fn far_lod_budget_usage_layered(
    config: &FarLodConfig,
    near_layers: i32,
) -> Result<FarLodBudgetUsage, FarLodError> {
    let plans = plan_layers(ChunkPos { x: 0, y: 0, z: 0 }, 0, near_layers, config)?;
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

/// Builds one layered far-LOD window with a fresh bounded cache and a near window spanning
/// `near_layers` vertical chunk layers.
///
/// # Errors
/// Returns configuration, budget, cancellation, generation or meshing failures.
pub fn build_far_lod_window_layered(
    source: &BootstrapTerrainSource,
    world: &World,
    center: ChunkPos,
    near_radius: i32,
    near_layers: i32,
    config: &FarLodConfig,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    let mut cache = FarLodCache::default();
    build_far_lod_window_with_cache_layered(
        source,
        world,
        center,
        near_radius,
        near_layers,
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
    build_far_lod_window_with_cache_layered(
        source,
        world,
        center,
        near_radius,
        1,
        config,
        cache,
        cancel,
    )
}

/// Rebuilds a far-LOD window after world edits using the shared cache.
///
/// The cache invalidates only edited macros and their same-LOD neighbors (see
/// [`FarLodCache`]); unrelated raw volumes and meshes are reused, so a streaming worker can
/// refresh the far layer without re-deriving the terrain window. The result is identical to
/// a fresh build for the updated world.
///
/// # Errors
/// Returns configuration, budget, cancellation, generation or meshing failures.
pub fn refresh_far_lod_after_edits(
    source: &BootstrapTerrainSource,
    world: &World,
    center: ChunkPos,
    near_radius: i32,
    config: &FarLodConfig,
    cache: &mut FarLodCache,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    build_far_lod_window_with_cache(source, world, center, near_radius, config, cache, cancel)
}

/// Layered [`refresh_far_lod_after_edits`] for a near window spanning `near_layers`
/// vertical chunk layers. Uses the same cache invalidation/eviction semantics.
///
/// # Errors
/// Returns configuration, budget, cancellation, generation or meshing failures.
/// Layered [`refresh_far_lod_after_edits`] (no transported chunk light; legacy wrapper).
///
/// Use [`refresh_far_lod_after_edits_layered_lit`] to transport derived chunk light into
/// the coarse macro light field.
///
/// # Errors
/// Returns configuration, budget, cancellation, generation or meshing failures.
#[expect(
    clippy::too_many_arguments,
    reason = "layered refresh carries source, world, placement, near layers, cache, config and cancellation"
)]
pub fn refresh_far_lod_after_edits_layered(
    source: &BootstrapTerrainSource,
    world: &World,
    center: ChunkPos,
    near_radius: i32,
    near_layers: i32,
    config: &FarLodConfig,
    cache: &mut FarLodCache,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    let lights = BTreeMap::new();
    refresh_far_lod_after_edits_layered_lit(
        source,
        world,
        center,
        near_radius,
        near_layers,
        config,
        cache,
        &lights,
        cancel,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "layered refresh carries source, world, placement, near layers, cache, config and cancellation"
)]
pub fn refresh_far_lod_after_edits_layered_lit(
    source: &BootstrapTerrainSource,
    world: &World,
    center: ChunkPos,
    near_radius: i32,
    near_layers: i32,
    config: &FarLodConfig,
    cache: &mut FarLodCache,
    chunk_lights: &BTreeMap<ChunkPos, LightVolume>,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    build_far_lod_window_with_cache_layered_lit(
        source,
        world,
        center,
        near_radius,
        near_layers,
        config,
        cache,
        chunk_lights,
        cancel,
    )
}

/// Layered cached build: selects far macro Y layers covering `center.y .. + near_layers`
/// vertical near chunk layers and masks the full near horizontal column range across every
/// selected macro Y layer. With `near_layers = 1` this matches the single-layer path.
/// Actual candidate and unique source-chunk counts are enforced against
/// [`MAX_FAR_LOD_MACRO_CHUNKS`] and [`MAX_FAR_LOD_SOURCE_CHUNKS`] before generation; use
/// [`FarLodConfig::validate_for_near_layers`] or [`far_lod_budget_usage_layered`] to
/// reject oversized layered windows up front (worst case at `near_radius = 0`).
///
/// # Errors
/// Returns configuration, budget, cancellation, generation or meshing failures.
/// Layered cached build without transported chunk light (legacy wrapper).
///
/// Use [`build_far_lod_window_with_cache_layered_lit`] to pass derived near-window chunk
/// light into the coarse macro field.
///
/// # Errors
/// Returns configuration, budget, cancellation, generation or meshing failures.
#[expect(
    clippy::too_many_arguments,
    reason = "layered build carries source, world, placement, near layers, cache, config and cancellation"
)]
pub fn build_far_lod_window_with_cache_layered(
    source: &BootstrapTerrainSource,
    world: &World,
    center: ChunkPos,
    near_radius: i32,
    near_layers: i32,
    config: &FarLodConfig,
    cache: &mut FarLodCache,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    let lights = BTreeMap::new();
    build_far_lod_window_with_cache_layered_lit(
        source,
        world,
        center,
        near_radius,
        near_layers,
        config,
        cache,
        &lights,
        cancel,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "layered build carries source, world, placement, cache, config and cancellation"
)]
pub fn build_far_lod_window_with_cache_layered_lit(
    source: &BootstrapTerrainSource,
    world: &World,
    center: ChunkPos,
    near_radius: i32,
    near_layers: i32,
    config: &FarLodConfig,
    cache: &mut FarLodCache,
    chunk_lights: &BTreeMap<ChunkPos, LightVolume>,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    if cancel.is_cancelled() {
        return Err(FarLodError::Cancelled);
    }
    let plans = plan_layers(center, near_radius, near_layers, config)?;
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
        &candidates,
        &identities,
        cache,
        context_hash,
        &mut metrics,
        cancel,
    )?;
    let mut window = build_window_meshes(
        world,
        config,
        volumes,
        metrics,
        cache,
        config_hash,
        chunk_lights,
        cancel,
    )?;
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
    for plan in plans {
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
            let (cutout, cutout_hash) = candidate_cutout(pos, &plan.exclusions)?;
            candidates.push(CandidatePlan {
                pos,
                chunks,
                cutout,
                cutout_hash,
            });
        }
    }
    Ok((candidates, unique))
}

fn finish_volume(
    mut cells: MacroCells,
    candidate: &CandidatePlan,
    metrics: &mut FarLodMetrics,
    volumes: &mut BTreeMap<MacroChunkPos, MaskedVolume>,
) -> Result<(), FarLodError> {
    metrics.masked_cells += clear_masked_macro_cells(&mut cells, &candidate.cutout);
    if macro_cells_are_empty(&cells) {
        metrics.elided_macro_chunks += 1;
    } else {
        volumes.insert(
            candidate.pos,
            MaskedVolume {
                cells,
                cutout: candidate.cutout,
                cutout_hash: candidate.cutout_hash,
            },
        );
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
    candidates: &[CandidatePlan],
    identities: &BTreeMap<ChunkPos, ChunkIdentity>,
    cache: &mut FarLodCache,
    context_hash: u64,
    metrics: &mut FarLodMetrics,
    cancel: &CancelToken,
) -> Result<BTreeMap<MacroChunkPos, MaskedVolume>, FarLodError> {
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
            finish_volume((*raw).clone(), candidate, metrics, &mut volumes)?;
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
        finish_volume(raw, candidate, metrics, &mut volumes)?;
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

#[expect(
    clippy::too_many_arguments,
    reason = "mesh build carries world, config, volumes, metrics, cache, config hash, light map and cancellation"
)]
fn build_window_meshes(
    world: &World,
    config: &FarLodConfig,
    volumes: BTreeMap<MacroChunkPos, MaskedVolume>,
    mut metrics: FarLodMetrics,
    cache: &mut FarLodCache,
    config_hash: u64,
    chunk_lights: &BTreeMap<ChunkPos, LightVolume>,
    cancel: &CancelToken,
) -> Result<FarLodWindow, FarLodError> {
    let registry = world.registry();
    let volume_cells: BTreeMap<MacroChunkPos, &MacroCells> = volumes
        .iter()
        .map(|(&pos, volume)| (pos, &volume.cells))
        .collect();
    let light_sampler = macro_light::MacroLightSampler::new(&volume_cells, chunk_lights, registry);
    let mut light_metrics = macro_light::FarLightMetrics::default();
    let hashes: BTreeMap<MacroChunkPos, u64> = volumes
        .iter()
        .map(|(&pos, volume)| (pos, macro_content_hash(&volume.cells)))
        .collect();
    let mut chunks = Vec::with_capacity(volumes.len());
    for (&pos, volume) in &volumes {
        if cancel.is_cancelled() {
            return Err(FarLodError::Cancelled);
        }
        let mut neighbors = [None; 26];
        let mut neighbor_hashes = [0_u64; 26];
        for (index, offset) in HALO_OFFSETS.into_iter().enumerate() {
            let Some(neighbor) = neighbor_position(pos, offset) else {
                continue;
            };
            neighbors[index] = volumes.get(&neighbor).map(|entry| &entry.cells);
            neighbor_hashes[index] = hashes.get(&neighbor).copied().unwrap_or(0);
        }
        let key = MacroCacheKey {
            pos,
            config_hash,
            cutout_hash: volume.cutout_hash,
            center_hash: hashes[&pos],
            neighbor_hashes,
        };
        if let Some(mesh) = cache.lookup(pos, &key) {
            accumulate_mesh_metrics(&mut metrics, &mesh);
            let quad_light = light_sampler.quad_lights(pos, &mesh);
            macro_light::accumulate_light_metrics(&mut light_metrics, &quad_light);
            chunks.push(FarLodMacro {
                pos,
                mesh,
                quad_light,
            });
            continue;
        }
        let input = MacroMeshingInput {
            center: &volume.cells,
            neighbors,
            registry,
            skirt_depth: MACRO_SKIRT_DEPTH,
            seam_sides: [MACRO_SKIRT_DEPTH; 4],
            cutout: Some(&volume.cutout),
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
        let quad_light = light_sampler.quad_lights(pos, &mesh);
        macro_light::accumulate_light_metrics(&mut light_metrics, &quad_light);
        chunks.push(FarLodMacro {
            pos,
            mesh,
            quad_light,
        });
    }
    metrics.light_quads = light_metrics.quads;
    metrics.sun_occluded_quads = light_metrics.sun_occluded;
    metrics.block_lit_quads = light_metrics.block_lit;
    metrics.sky_open_quads = light_metrics.sky_open;
    Ok(FarLodWindow {
        config: config.clone(),
        chunks,
        metrics,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    use voxy_core::{CHUNK_VOLUME, CancelToken, ChunkPos, WorldEpoch};
    use voxy_world::{
        BlockStateId, ChunkData, ChunkGenerator, EditSource, EditTxn, GeneratedChunk,
        GenerationError, GeneratorDescriptor, PalettedBlocks, ResourceKey, TerrainPalette,
        VoxelPos, VoxelWrite, WorldLimits, WorldSeed,
    };

    use super::*;
    use crate::{build_streamable_generated_scene, build_streamable_generated_scene_layered};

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

    /// Tall terrain: solid blocks `0..=70` across chunk layers `y = 0..=2`.
    ///
    /// Used for multi-layer near windows and far cutouts above the 64-block boundary.
    struct TallTerrain {
        palette: TerrainPalette,
    }

    impl ChunkGenerator for TallTerrain {
        fn descriptor(&self) -> GeneratorDescriptor {
            GeneratorDescriptor {
                id: Arc::from("voxy:test_tall_far_lod"),
                version: 1,
                parameters_hash: 11,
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

    /// Builds a fully resident synthetic world with a columnar height field and no
    /// vegetation so far-LOD seam geometry can be checked exactly.
    fn controlled_world(
        x_range: std::ops::RangeInclusive<i64>,
        z_range: std::ops::RangeInclusive<i64>,
        y_max_chunk: i64,
        air: BlockStateId,
        stone: BlockStateId,
        height: impl Fn(i64, i64) -> i64,
    ) -> (World, BootstrapTerrainSource) {
        let (scene, source) = flat_scene();
        let registry = scene.world.registry_handle();
        let mut world = World::new(
            WorldEpoch::new(1).unwrap(),
            registry,
            WorldLimits::default(),
        );
        for cy in 0..=y_max_chunk {
            for cx in x_range.clone() {
                for cz in z_range.clone() {
                    let mut dense = vec![air; CHUNK_VOLUME];
                    for ly in 0..32_i64 {
                        let gy = cy * 32 + ly;
                        for lz in 0..32_i64 {
                            let gz = cz * 32 + lz;
                            for lx in 0..32_i64 {
                                let gx = cx * 32 + lx;
                                if gy <= height(gx, gz) {
                                    dense[(lx + 32 * (lz + 32 * ly)) as usize] = stone;
                                }
                            }
                        }
                    }
                    let blocks = PalettedBlocks::from_dense(dense).unwrap();
                    world
                        .insert_generated(GeneratedChunk {
                            pos: ChunkPos {
                                x: cx,
                                y: cy,
                                z: cz,
                            },
                            data: ChunkData {
                                blocks,
                                block_data: BTreeMap::new(),
                            },
                        })
                        .unwrap();
                }
            }
        }
        (world, source)
    }

    fn block_ids(air: &mut BlockStateId, stone: &mut BlockStateId) {
        let (scene, _) = flat_scene();
        let registry = scene.world.registry();
        *air = registry
            .find(&ResourceKey::parse("voxy:air").unwrap())
            .unwrap();
        *stone = registry
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
    }

    fn top_face_blocks(window: &FarLodWindow, mut visit: impl FnMut(i64, i64, i64, i64, i64, i64)) {
        for macro_chunk in &window.chunks {
            let origin = macro_chunk.pos.block_origin().unwrap();
            let cell = macro_chunk.pos.cell_size();
            for quad in &macro_chunk.mesh.opaque {
                if quad.face != voxy_mesher::FaceDir::PosY {
                    continue;
                }
                let plane = origin[1] + i64::from(quad.origin[1]) * cell;
                let x0 = origin[0] + i64::from(quad.origin[0]) * cell;
                let x1 = x0 + i64::from(quad.extent_u.get()) * cell;
                let z0 = origin[2] + i64::from(quad.origin[2]) * cell;
                let z1 = z0 + i64::from(quad.extent_v.get()) * cell;
                visit(plane, x0, x1, z0, z1, cell);
            }
        }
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
        let mut cutout_intervals: Vec<(i64, i64)> = Vec::new();
        let mut cutout_skirt = false;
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
                    && quad.origin[2] == 0
                {
                    let y0 = origin[1] + i64::from(quad.origin[1]) * cell;
                    let y1 = y0 + i64::from(quad.extent_v.get()) * cell;
                    cutout_intervals.push((y0, y1));
                    if quad.extent_v.get() == MACRO_SKIRT_DEPTH {
                        cutout_skirt = true;
                    }
                }
            }
        }
        cutout_intervals.sort_unstable();
        let mut covered = 0_i64;
        for (y0, y1) in cutout_intervals {
            assert!(
                y0 >= covered,
                "cutout wall must not duplicate or overlap faces at y={y0} (covered {covered})"
            );
            // Overhanging tree canopies may leave a legitimate air gap above the ground
            // wall, but the ground column itself must stay gap-free.
            if y0 > covered {
                assert!(
                    covered >= 12,
                    "gap in ground cutout wall at y={covered}..{y0}"
                );
            }
            covered = y1.max(covered);
        }
        assert!(covered >= 12, "cutout wall covers ground to far surface");
        assert!(cutout_skirt, "cutout boundary carries a stitching skirt");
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
    #[expect(
        clippy::too_many_lines,
        reason = "layered budget matrix covers verifier values, max layer spans, monotonicity and startup agreement"
    )]
    fn layered_budget_usage_is_an_upper_bound_and_matches_startup_limits() {
        let default = FarLodConfig::default_hierarchical();
        // Single-layer budget is unchanged and equals the layered form at near_layers = 1.
        assert_eq!(
            far_lod_budget_usage(&default).unwrap(),
            far_lod_budget_usage_layered(&default, 1).unwrap()
        );
        let usage = |config: &FarLodConfig, near_layers: i32| {
            far_lod_budget_usage_layered(config, near_layers).unwrap()
        };
        // Verifier-reported layered usage for the default hierarchy.
        assert_eq!(
            usage(&default, 12),
            FarLodBudgetUsage {
                macro_candidates: 225,
                source_chunks: 4800,
            }
        );
        assert_eq!(
            usage(&default, 16),
            FarLodBudgetUsage {
                macro_candidates: 300,
                source_chunks: 6400,
            }
        );
        assert_eq!(
            usage(&default, 8),
            FarLodBudgetUsage {
                macro_candidates: 150,
                source_chunks: 3200,
            }
        );
        assert_eq!(
            usage(&default, 9),
            FarLodBudgetUsage {
                macro_candidates: 200,
                source_chunks: 4800,
            }
        );
        assert_eq!(default.max_near_layers_within_budget().unwrap(), 8);
        default.validate_for_near_layers(1).unwrap();
        default.validate_for_near_layers(8).unwrap();
        assert_eq!(
            default.validate_for_near_layers(9),
            Err(FarLodError::SourceBudget)
        );
        assert_eq!(
            default.validate_for_near_layers(12),
            Err(FarLodError::SourceBudget)
        );
        assert_eq!(
            default.validate_for_near_layers(16),
            Err(FarLodError::MacroBudget)
        );
        assert_eq!(
            default.validate_for_near_layers(0),
            Err(FarLodError::InvalidConfig(
                "near vertical layers must be 1..=16 chunk layers"
            ))
        );
        assert_eq!(
            default.validate_for_near_layers(17),
            Err(FarLodError::InvalidConfig(
                "near vertical layers must be 1..=16 chunk layers"
            ))
        );

        // Budgets and max layer spans for other accepted configurations.
        let single_2_3 = FarLodConfig::single(2, 3).unwrap();
        assert_eq!(usage(&single_2_3, 4).source_chunks, 3136);
        assert!(usage(&single_2_3, 4).within_limits());
        assert!(usage(&single_2_3, 5).source_chunks > MAX_FAR_LOD_SOURCE_CHUNKS);
        assert_eq!(single_2_3.max_near_layers_within_budget().unwrap(), 4);
        let single_1_4 = FarLodConfig::single(1, 4).unwrap();
        assert_eq!(
            usage(&single_1_4, 6),
            FarLodBudgetUsage {
                macro_candidates: 243,
                source_chunks: 1944,
            }
        );
        assert!(usage(&single_1_4, 7).macro_candidates > MAX_FAR_LOD_MACRO_CHUNKS);
        assert_eq!(single_1_4.max_near_layers_within_budget().unwrap(), 6);
        let single_1_2 = FarLodConfig::single(1, 2).unwrap();
        assert_eq!(single_1_2.max_near_layers_within_budget().unwrap(), 16);
        assert!(usage(&single_1_2, 16).within_limits());
        let single_1_1 = FarLodConfig::single(1, 1).unwrap();
        assert_eq!(single_1_1.max_near_layers_within_budget().unwrap(), 16);

        // Candidate and source usage are monotonic non-decreasing in near_layers, so a
        // worst-case budget at near_radius=0 is an upper bound for any near radius.
        for config in [&default, &single_2_3, &single_1_4, &single_1_2] {
            let mut previous = FarLodBudgetUsage::default();
            for near_layers in 1..=MAX_NEAR_VERTICAL_LAYERS {
                let current = usage(config, near_layers);
                assert!(current.macro_candidates >= previous.macro_candidates);
                assert!(current.source_chunks >= previous.source_chunks);
                previous = current;
            }
        }

        // Startup agrees with the layered static budget: oversized layered windows fail
        // before generating or meshing any source chunk.
        let (scene, source) = flat_scene();
        let cancel = CancelToken::new();
        assert_eq!(
            build_far_lod_window_layered(
                &source,
                &scene.world,
                scene.anchor,
                0,
                12,
                &default,
                &cancel,
            ),
            Err(FarLodError::SourceBudget)
        );
        assert_eq!(
            build_far_lod_window_layered(
                &source,
                &scene.world,
                scene.anchor,
                0,
                16,
                &default,
                &cancel,
            ),
            Err(FarLodError::MacroBudget)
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

    fn assert_vertical_tiling(intervals: &[(i64, i64)], top: i64, label: &str) {
        let mut covered = 0_i64;
        for &(start, end) in intervals {
            assert_eq!(
                start, covered,
                "{label}: intervals must tile without gaps or duplicates"
            );
            covered = end;
        }
        assert_eq!(covered, top, "{label}: wall must reach the expected top");
    }

    #[test]
    fn lod_seam_stitching_is_watertight_for_inner_above_and_below_outer() {
        let (mut air, mut stone) = (BlockStateId::AIR, BlockStateId::AIR);
        block_ids(&mut air, &mut stone);
        let config = FarLodConfig::hierarchical(1).unwrap();
        let cancel = CancelToken::new();
        for inner_high in [true, false] {
            let height = |x: i64, z: i64| {
                let inner = (-64..128).contains(&x) && (-64..128).contains(&z);
                if inner == inner_high { 40 } else { 10 }
            };
            let (world, source) = controlled_world(-4..=7, -4..=7, 3, air, stone, height);
            let window =
                build_far_lod_window(&source, &world, ChunkPos::default(), 1, &config, &cancel)
                    .unwrap();
            // Seam plane x = 128 between the lod1 inner region and the lod2 outer ring.
            let mut inner_intervals = Vec::new();
            let mut outer_intervals = Vec::new();
            for macro_chunk in &window.chunks {
                let origin = macro_chunk.pos.block_origin().unwrap();
                let cell = macro_chunk.pos.cell_size();
                for quad in &macro_chunk.mesh.opaque {
                    let is_inner_wall =
                        macro_chunk.pos.lod == 1 && quad.face == voxy_mesher::FaceDir::PosX;
                    let is_outer_wall =
                        macro_chunk.pos.lod == 2 && quad.face == voxy_mesher::FaceDir::NegX;
                    if !is_inner_wall && !is_outer_wall {
                        continue;
                    }
                    let plane = origin[0] + i64::from(quad.origin[0]) * cell;
                    if plane != 128 {
                        continue;
                    }
                    let u0 = origin[2] + i64::from(quad.origin[2]) * cell;
                    let u1 = u0 + i64::from(quad.extent_u.get()) * cell;
                    if !(u0 <= 0 && 0 < u1) {
                        continue;
                    }
                    let v0 = origin[1] + i64::from(quad.origin[1]) * cell;
                    let v1 = v0 + i64::from(quad.extent_v.get()) * cell;
                    if is_inner_wall {
                        inner_intervals.push((v0, v1));
                    } else {
                        outer_intervals.push((v0, v1));
                    }
                }
            }
            inner_intervals.sort_unstable();
            outer_intervals.sort_unstable();
            let (inner_top, outer_top) = if inner_high { (42, 12) } else { (12, 44) };
            assert_vertical_tiling(&inner_intervals, inner_top, "inner wall");
            assert_vertical_tiling(&outer_intervals, outer_top, "outer wall");
            // Each layer carries its top stitching skirt (2 coarse cells long).
            assert!(
                inner_intervals
                    .iter()
                    .any(|&(a, b)| b == inner_top && b - a == 4),
                "inner seam skirt missing"
            );
            assert!(
                outer_intervals
                    .iter()
                    .any(|&(a, b)| b == outer_top && b - a == 8),
                "outer seam skirt missing"
            );
            // The two layers' walls are opposite-facing and together cover the full step.
            let mut combined = inner_intervals;
            combined.extend(outer_intervals);
            combined.sort_unstable();
            let mut covered = 0_i64;
            for (start, end) in combined {
                assert!(start <= covered, "gap in combined LOD seam at y={start}");
                covered = covered.max(end);
            }
            assert_eq!(covered, inner_top.max(outer_top));
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "layered window scenario covers selection, masking, tops, budget bounds and default equivalence"
    )]
    fn layered_near_window_selects_full_y_and_masks_cutout_over_all_layers() {
        let (mut air, mut stone) = (BlockStateId::AIR, BlockStateId::AIR);
        block_ids(&mut air, &mut stone);
        let config = FarLodConfig::single(1, 1).unwrap();
        let cancel = CancelToken::new();
        let (world, source) = controlled_world(-2..=3, -2..=3, 3, air, stone, |_, _| 70);
        let sel_one = select_far_macro_chunks_layered(ChunkPos::default(), 0, 1, &config).unwrap();
        let sel_three =
            select_far_macro_chunks_layered(ChunkPos::default(), 0, 3, &config).unwrap();
        assert!(sel_one.iter().all(|pos| pos.y == 0));
        assert!(sel_three.iter().any(|pos| pos.y == 1));
        assert!(sel_three.len() > sel_one.len());
        assert!(select_far_macro_chunks_layered(ChunkPos::default(), 0, 0, &config).is_err());
        assert!(select_far_macro_chunks_layered(ChunkPos::default(), 0, 17, &config).is_err());
        let one = build_far_lod_window_layered(
            &source,
            &world,
            ChunkPos::default(),
            0,
            1,
            &config,
            &cancel,
        )
        .unwrap();
        let three = build_far_lod_window_layered(
            &source,
            &world,
            ChunkPos::default(),
            0,
            3,
            &config,
            &cancel,
        )
        .unwrap();
        assert!(one.chunks.iter().all(|chunk| chunk.pos.y == 0));
        assert!(three.chunks.iter().any(|chunk| chunk.pos.y == 1));
        let usage_three = far_lod_budget_usage_layered(&config, 3).unwrap();
        assert!(usage_three.within_limits());
        assert!(three.metrics.macro_candidates <= usage_three.macro_candidates);
        assert!(
            three.metrics.source_chunks_generated + three.metrics.source_chunks_resident
                <= usage_three.source_chunks
        );
        // Four layers fit the world's resident chunk range and stay inside the layered
        // budget; the upper macro layer is still selected and masked at the cutout.
        let four = build_far_lod_window_layered(
            &source,
            &world,
            ChunkPos::default(),
            0,
            4,
            &config,
            &cancel,
        )
        .unwrap();
        let usage_four = far_lod_budget_usage_layered(&config, 4).unwrap();
        assert!(usage_four.within_limits());
        assert!(four.chunks.iter().any(|chunk| chunk.pos.y == 1));
        assert!(four.metrics.macro_candidates <= usage_four.macro_candidates);
        assert!(
            four.metrics.source_chunks_generated + four.metrics.source_chunks_resident
                <= usage_four.source_chunks
        );
        let near = near_block_bounds(ChunkPos::default(), 0).unwrap();
        let mut one_top = 0_i64;
        let mut three_top = 0_i64;
        let mut four_top = 0_i64;
        for window in [&one, &three, &four] {
            top_face_blocks(window, |_plane, x0, x1, z0, z1, _| {
                let overlaps =
                    x0 < near.max[0] && x1 > near.min[0] && z0 < near.max[2] && z1 > near.min[2];
                assert!(
                    !overlaps,
                    "far top overlaps near cutout: {x0}..{x1}, {z0}..{z1}"
                );
            });
        }
        top_face_blocks(&one, |plane, _, _, _, _, _| one_top = one_top.max(plane));
        top_face_blocks(&three, |plane, _, _, _, _, _| {
            three_top = three_top.max(plane);
        });
        top_face_blocks(&four, |plane, _, _, _, _, _| {
            four_top = four_top.max(plane);
        });
        assert_eq!(
            one_top, 64,
            "one-layer near selects only the lod1 macro layer"
        );
        assert_eq!(
            three_top, 72,
            "three-layer near selects the upper macro layer"
        );
        assert_eq!(four_top, 72);
        // When terrain fits in one macro chunk, extra near layers only select empty
        // upper macros that elide; the far window is identical to the default.
        let (scene, source) = flat_scene();
        let config = FarLodConfig::single(1, 2).unwrap();
        let base = build_far_lod_window_layered(
            &source,
            &scene.world,
            scene.anchor,
            0,
            1,
            &config,
            &cancel,
        )
        .unwrap();
        let layered = build_far_lod_window_layered(
            &source,
            &scene.world,
            scene.anchor,
            0,
            3,
            &config,
            &cancel,
        )
        .unwrap();
        assert_eq!(base.chunks, layered.chunks);
        assert_eq!(base.fingerprint(), layered.fingerprint());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "end-to-end edit refresh scenario: cache metrics, geometry, handoff and determinism"
    )]
    fn refresh_after_edits_rebuilds_only_affected_macros_and_keeps_handoff() {
        let (mut air, mut stone) = (BlockStateId::AIR, BlockStateId::AIR);
        block_ids(&mut air, &mut stone);
        let (mut world, source) = controlled_world(-4..=7, -4..=7, 3, air, stone, |_, _| 10);
        let config = FarLodConfig::single(1, 2).unwrap();
        let center = ChunkPos::default();
        let cancel = CancelToken::new();
        let mut cache = FarLodCache::default();
        let cold = build_far_lod_window_with_cache(
            &source, &world, center, 0, &config, &mut cache, &cancel,
        )
        .unwrap();
        assert_eq!(cold.metrics.macro_chunks, 25);
        assert!(!far_lod_chunk_edits_affect_far(
            center,
            0,
            &[ChunkPos { x: 0, y: 0, z: 0 }]
        ));
        assert!(far_lod_chunk_edits_affect_far(
            center,
            0,
            &[ChunkPos { x: 1, y: 0, z: 0 }]
        ));
        let before = cache.stats();
        world
            .commit(EditTxn {
                source: EditSource::Editor,
                expected: vec![],
                writes: vec![VoxelWrite {
                    pos: VoxelPos { x: 40, y: 20, z: 5 },
                    block: stone,
                }],
            })
            .unwrap();
        let refreshed =
            refresh_far_lod_after_edits(&source, &world, center, 0, &config, &mut cache, &cancel)
                .unwrap();
        assert_eq!(refreshed.metrics.cache_hits, 16);
        assert_eq!(refreshed.metrics.cache_misses, 9);
        assert_eq!(refreshed.metrics.source_chunks_generated, 0);
        assert_eq!(refreshed.metrics.source_chunks_resident, 8);
        let after = cache.stats();
        assert_eq!(after.volume_misses - before.volume_misses, 1);
        assert_eq!(after.volume_hits - before.volume_hits, 24);
        assert_ne!(refreshed.fingerprint(), cold.fingerprint());
        let fresh = build_far_lod_window(&source, &world, center, 0, &config, &cancel).unwrap();
        assert_eq!(refreshed.fingerprint(), fresh.fingerprint());
        // The far mesh contains the raised block at coarse cell (20, 10, 2): top at y=22.
        let macro_zero = refreshed
            .chunks
            .iter()
            .find(|chunk| chunk.pos == MacroChunkPos::new(1, 0, 0, 0).unwrap())
            .unwrap();
        let mut edited_top = false;
        top_face_blocks(
            &FarLodWindow {
                config: config.clone(),
                chunks: vec![FarLodMacro {
                    pos: macro_zero.pos,
                    mesh: macro_zero.mesh.clone(),
                    quad_light: Vec::new(),
                }],
                metrics: FarLodMetrics::default(),
            },
            |plane, x0, x1, z0, z1, _| {
                if plane == 22 && x0 <= 40 && 40 < x1 && z0 <= 4 && 4 < z1 {
                    edited_top = true;
                }
            },
        );
        assert!(
            edited_top,
            "edited far block must appear in the refreshed mesh"
        );
        // Near/far handoff: no far top face over the near cutout, and the cutout wall at
        // x = 32 still covers the ground column without gaps or duplicates.
        let near = near_block_bounds(center, 0).unwrap();
        top_face_blocks(&refreshed, |_, x0, x1, z0, z1, _| {
            let overlaps =
                x0 < near.max[0] && x1 > near.min[0] && z0 < near.max[2] && z1 > near.min[2];
            assert!(!overlaps, "far top overlaps near after edit");
        });
        let mut wall = Vec::new();
        for macro_chunk in &refreshed.chunks {
            let origin = macro_chunk.pos.block_origin().unwrap();
            let cell = macro_chunk.pos.cell_size();
            for quad in &macro_chunk.mesh.opaque {
                if quad.face == voxy_mesher::FaceDir::NegX
                    && origin[0] + i64::from(quad.origin[0]) * cell == near.max[0]
                    && quad.origin[2] == 0
                {
                    let y0 = origin[1] + i64::from(quad.origin[1]) * cell;
                    wall.push((y0, y0 + i64::from(quad.extent_v.get()) * cell));
                }
            }
        }
        wall.sort_unstable();
        assert_vertical_tiling(&wall, 12, "cutout wall after edit");
        // Deterministic second refresh: every volume and mesh is reused.
        let before_second = cache.stats();
        let again =
            refresh_far_lod_after_edits(&source, &world, center, 0, &config, &mut cache, &cancel)
                .unwrap();
        assert_eq!(again.metrics.cache_hits, again.metrics.macro_chunks);
        assert_eq!(again.metrics.cache_misses, 0);
        assert_eq!(again.fingerprint(), refreshed.fingerprint());
        assert_eq!(cache.stats().volume_hits - before_second.volume_hits, 25);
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

    #[test]
    fn layered_near_window_owns_tall_terrain_columns_and_masks_far_cutout_above_64() {
        let (scene, source) =
            build_streamable_generated_scene_layered(23, 0, 3, false, |palette, _water| {
                Ok(Box::new(TallTerrain { palette }))
            })
            .unwrap();
        let pos = |y| ChunkPos { x: 0, y, z: 0 };
        let near_chunks: BTreeSet<_> = scene.chunks.iter().map(|chunk| chunk.pos.y).collect();
        assert_eq!(near_chunks, BTreeSet::from([0, 1, 2]));
        let chunk_at = |y| {
            scene
                .chunks
                .iter()
                .find(|chunk| chunk.pos == pos(y))
                .unwrap()
        };
        // Vertical sky propagation: the fully buried middle layer receives no sky or
        // block light, while the top layer above the terrain surface is lit.
        assert!(
            chunk_at(1).light.bytes().iter().all(|&byte| byte == 0),
            "buried layer should be dark"
        );
        assert!(
            chunk_at(2).light.bytes().iter().any(|&byte| byte != 0),
            "top layer should receive sky light"
        );
        assert!(chunk_at(2).mesh.quad_count() > 0);
        // The near window owns the full y=0..3 chunk columns at x=z=0..32.
        assert!(scene.world.chunk(ChunkPos { x: 0, y: 2, z: 0 }).is_some());

        let config = FarLodConfig::single(1, 1).unwrap();
        let usage = far_lod_budget_usage_layered(&config, 3).unwrap();
        assert!(usage.within_limits());
        let far = build_far_lod_window_layered(
            &source,
            &scene.world,
            scene.anchor,
            0,
            3,
            &config,
            &CancelToken::new(),
        )
        .unwrap();
        assert!(far.metrics.macro_candidates <= usage.macro_candidates);
        assert!(
            far.metrics.source_chunks_generated + far.metrics.source_chunks_resident
                <= usage.source_chunks
        );
        assert!(far.metrics.masked_cells > 0);
        assert!(far.chunks.iter().any(|chunk| chunk.pos.y == 1));
        let near = near_block_bounds(scene.anchor, 0).unwrap();
        let mut top_planes = BTreeSet::new();
        top_face_blocks(&far, |plane, x0, x1, z0, z1, _| {
            assert!(
                !(x0 < near.max[0] && x1 > near.min[0] && z0 < near.max[2] && z1 > near.min[2]),
                "far top overlaps layered near cutout: {x0}..{x1}, {z0}..{z1}"
            );
            top_planes.insert(plane);
        });
        assert!(
            top_planes.contains(&72),
            "far layer should expose terrain above 64 outside the near cutout: {top_planes:?}"
        );
    }
    #[test]
    fn macro_light_transport_metrics_and_build_cost() {
        use std::time::Instant;
        let (scene, source) = flat_scene();
        let config = FarLodConfig::default_hierarchical();
        let cancel = CancelToken::new();
        let lights: BTreeMap<_, _> = scene
            .chunks
            .iter()
            .map(|chunk| (chunk.pos, chunk.light.clone()))
            .collect();
        let mut cache = FarLodCache::default();
        let started = Instant::now();
        let lit = build_far_lod_window_with_cache_layered_lit(
            &source,
            &scene.world,
            scene.anchor,
            0,
            2,
            &config,
            &mut cache,
            &lights,
            &cancel,
        )
        .unwrap();
        let lit_ms = started.elapsed().as_secs_f64() * 1000.0;
        let mut plain_cache = FarLodCache::default();
        let empty = BTreeMap::new();
        let started = Instant::now();
        let plain = build_far_lod_window_with_cache_layered_lit(
            &source,
            &scene.world,
            scene.anchor,
            0,
            2,
            &config,
            &mut plain_cache,
            &empty,
            &cancel,
        )
        .unwrap();
        let plain_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(lit.metrics.light_quads, lit.metrics.quads);
        assert_eq!(plain.metrics.light_quads, plain.metrics.quads);
        for chunk in &lit.chunks {
            assert_eq!(chunk.quad_light.len(), chunk.mesh.quad_count());
        }
        assert!(
            lit.fingerprint() != plain.fingerprint(),
            "transported chunk lights must change coarse far light samples"
        );
        assert!(lit.metrics.sun_occluded_quads <= lit.metrics.quads);
        println!(
            "far macro light build: macros={} quads={} light_quads={} sun_occluded={} block_lit={} sky_open={} transport_changed=true lit_ms={lit_ms:.2} plain_ms={plain_ms:.2}",
            lit.metrics.macro_chunks,
            lit.metrics.quads,
            lit.metrics.light_quads,
            lit.metrics.sun_occluded_quads,
            lit.metrics.block_lit_quads,
            lit.metrics.sky_open_quads,
        );
    }
}
