//! Bounded cross-tick voxel-DDA occlusion cache for host-owned worlds.

use super::voxel_occlusion_gain;
use std::collections::{HashMap, VecDeque};
use voxy_world::World;

/// Maximum cached listener→source DDA gains retained per external world cache.
pub const EXTERNAL_VOXEL_CACHE_ENTRIES: usize = 8;

/// Observable counters for [`ExternalVoxelOcclusionCache`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExternalVoxelCacheStats {
    /// DDA gains computed (cache misses).
    pub builds: u64,
    /// Extractions that reused a cached gain at the same revision/positions.
    pub reuses: u64,
    /// Entries evicted by the bounded FIFO capacity.
    pub evictions: u64,
    /// Entries dropped when the host-provided world revision changed.
    pub invalidations: u64,
    /// Current number of cached gains.
    pub entries: usize,
    /// Last revision observed by the cache (`0` when unused).
    pub revision: u64,
}

/// Bounded cross-tick DDA-gain cache for a host-owned `voxy_world::World`.
///
/// Keys are exact `(listener_bits, source_bits)` pairs; values are the bounded
/// voxel DDA gain computed by [`crate::voxel_world_occlusion_gain`]. When the host
/// reports a different `world_revision`, all entries are invalidated before the
/// next extraction (the caller must bump the revision on every world edit,
/// streaming/residency change or world replacement). Idle/static geometry with
/// unchanged revision therefore reuses gains across ticks, while moving
/// listeners/sources miss and build new entries. Capacity is
/// [`EXTERNAL_VOXEL_CACHE_ENTRIES`] with FIFO eviction; nonfinite/overflowing
/// positions still produce a deterministic key and the adapter's fallback gain.
#[derive(Debug, Default)]
pub struct ExternalVoxelOcclusionCache {
    entries: HashMap<[u32; 6], f32>,
    order: VecDeque<[u32; 6]>,
    revision: Option<u64>,
    stats: ExternalVoxelCacheStats,
}

impl ExternalVoxelOcclusionCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn begin_revision(&mut self, revision: u64) {
        if self.revision == Some(revision) {
            return;
        }
        self.stats.invalidations = self
            .stats
            .invalidations
            .saturating_add(self.entries.len() as u64);
        self.entries.clear();
        self.order.clear();
        self.revision = Some(revision);
        self.stats.revision = revision;
    }

    /// Cached or freshly computed voxel occlusion gain for one segment at
    /// `world_revision`.
    pub fn occlusion_gain(
        &mut self,
        world: &World,
        world_revision: u64,
        listener: [f32; 3],
        source: [f32; 3],
    ) -> f32 {
        self.begin_revision(world_revision);
        let listener_bits = listener.map(f32::to_bits);
        let source_bits = source.map(f32::to_bits);
        let key = [
            listener_bits[0],
            listener_bits[1],
            listener_bits[2],
            source_bits[0],
            source_bits[1],
            source_bits[2],
        ];
        if let Some(&gain) = self.entries.get(&key) {
            self.stats.reuses = self.stats.reuses.saturating_add(1);
            return gain;
        }
        let gain = voxel_occlusion_gain(world, listener, source);
        while self.entries.len() >= EXTERNAL_VOXEL_CACHE_ENTRIES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if self.entries.remove(&oldest).is_some() {
                self.stats.evictions = self.stats.evictions.saturating_add(1);
            }
        }
        self.order.push_back(key);
        self.entries.insert(key, gain);
        self.stats.builds = self.stats.builds.saturating_add(1);
        gain
    }

    /// Snapshot of cache counters and occupancy.
    #[must_use]
    pub fn stats(&self) -> ExternalVoxelCacheStats {
        ExternalVoxelCacheStats {
            entries: self.entries.len(),
            ..self.stats
        }
    }
}
