//! Canonical, renderer-independent voxel world state.

mod block;
mod chunk;
mod generator;
mod macro_chunk;
mod terrain;
mod world;
pub use terrain::{
    Biome, ProceduralTerrainGenerator, TerrainColumn, bilinear_climate_blend,
    orographic_precipitation_multiplier, stream_power_fluvial_incision_rate,
};

pub use block::{
    BlockDef, BlockRegistry, BlockStateId, CollisionShape, InterfaceGroupId, MaterialId, Occlusion,
    RegistryError, RenderKind, ResourceKey,
};
pub use chunk::{
    ChunkData, ChunkError, ChunkRevision, ChunkSnapshot, PalettedBlocks, SparseChunkOctreeMask,
    chunk_shannon_entropy_bits_per_voxel, optimal_palette_bit_width,
};
pub use generator::{
    ChunkGenerator, GeneratedChunk, GenerationError, GeneratorDescriptor, SimpleTerrainGenerator,
    TerrainPalette, WorldSeed,
};
pub use macro_chunk::{
    BlockBounds, MACRO_EDGE, MACRO_MASK_WORDS, MACRO_SKIRT_DEPTH, MACRO_VOLUME, MAX_MACRO_LOD,
    MIN_MACRO_LOD, MacroCellMask, MacroCells, MacroChunkPos, clear_masked_macro_cells,
    downsample_macro_chunk, empty_macro_cells, macro_cells_are_empty, mark_macro_cells,
    mask_macro_cells, mask_macro_cells_marked, sample_macro_chunk,
};
pub use voxy_core::{CHUNK_EDGE, CHUNK_VOLUME, ChunkPos, LocalIndex, LocalPos, VoxelPos};
pub use world::{
    ChunkDelta, CommitError, CommitId, CommitReceipt, DirtyBounds, DurabilityTicket, EditSource,
    EditTxn, InverseEdit, Sample, UnavailableReason, VoxelView, VoxelWrite, World, WorldLimits,
};

mod vegetation;
pub use vegetation::{
    VegetationGenerator, VegetationPalette, can_plant_on_slope, self_thinning_canopy_competition,
};
