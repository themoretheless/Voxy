use super::*;

pub const WINDOW_CHARGE: usize = 64 * 1024 * 1024;
pub const ARCHIVE: TerrainArchiveLimits = TerrainArchiveLimits {
    max_chunks: 8,
    max_bytes: 256 * 1024,
};
pub const GPU_LIMIT: u64 = 128 * 1024 * 1024;
pub const REBUILD_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Charge {
    pub resident_chunks: usize,
    pub visible_chunks: usize,
    pub voxels: usize,
    pub blocks_and_data: usize,
    pub quads: usize,
    pub meshes: usize,
    pub lighting: usize,
    pub total: usize,
}
pub fn derived(chunk: &BootstrapChunk) -> usize {
    let m = &chunk.mesh;
    std::mem::size_of_val(m.opaque.as_ref())
        + std::mem::size_of_val(m.cutout.as_ref())
        + std::mem::size_of_val(m.translucent.as_ref())
        + chunk.light.bytes().len()
}
pub fn window(world: &World, chunks: &Chunks, radius: i32) -> Result<Charge> {
    let mut usage = Charge::default();
    for pos in world.resident_chunk_positions() {
        let chunk = world.chunk(pos).ok_or("missing resident")?;
        usage.resident_chunks += 1;
        usage.blocks_and_data = usage
            .blocks_and_data
            .checked_add(chunk.data.payload_bytes().ok_or("payload overflow")?)
            .ok_or("window overflow")?;
    }
    usage.voxels = usage.resident_chunks * voxy_core::CHUNK_VOLUME;
    usage.visible_chunks = chunks.len();
    let side = 2 * radius as usize + 1;
    if usage.visible_chunks != side * side || usage.resident_chunks != 3 * (side + 2).pow(2) {
        return Err("incomplete visible window or halo".into());
    }
    for chunk in chunks.values() {
        usage.quads += chunk.mesh.quad_count();
        usage.meshes += derived(chunk) - chunk.light.bytes().len();
        usage.lighting += chunk.light.bytes().len();
    }
    usage.total = usage.blocks_and_data + usage.meshes + usage.lighting;
    if usage.total > WINDOW_CHARGE {
        return Err(format!("window payload exceeds limit: {usage:?}"));
    }
    Ok(usage)
}

pub fn compare(world: &World, chunks: &Chunks, positions: &[ChunkPos]) -> Result<usize> {
    let mut verified = 0;
    // A fresh full rebuild bypasses reuse and the worker completion queue.
    for part in positions.chunks(16) {
        let reference = rebuild_bootstrap_chunks(world, part, 0).map_err(error)?;
        if reference.len() != part.len() {
            return Err("truncated rebuild oracle".into());
        }
        for chunk in reference {
            let candidate = chunks.get(&chunk.pos).ok_or("missing visible chunk")?;
            if candidate.mesh != chunk.mesh
                || candidate.light.bytes() != chunk.light.bytes()
                || candidate.light.stamp.center != chunk.light.stamp.center
                || candidate.light.stamp.faces != chunk.light.stamp.faces
                || candidate.light.stamp.registry_epoch != chunk.light.stamp.registry_epoch
            {
                return Err(format!("mesh or light differs at {:?}", chunk.pos));
            }
            verified += 1;
        }
    }
    Ok(verified)
}
