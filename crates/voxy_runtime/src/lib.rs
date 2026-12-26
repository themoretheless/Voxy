//! Renderer-neutral authoritative runtime contracts.

mod bootstrap;
mod far_lod;
mod frame_loop;
pub use far_lod::{
    DEFAULT_FAR_LOD_CACHE_BYTES, DEFAULT_FAR_LOD_CACHE_CHUNKS, DEFAULT_FAR_LOD_NEAR_RADIUS,
    FarLodBudgetUsage, FarLodCache, FarLodCacheStats, FarLodConfig, FarLodError, FarLodLayer,
    FarLodMacro, FarLodMetrics, FarLodWindow, FarQuadLight, MAX_FAR_LOD_LAYERS,
    MAX_FAR_LOD_MACRO_CHUNKS, MAX_FAR_LOD_RADIUS, MAX_FAR_LOD_SOURCE_CHUNKS,
    MAX_NEAR_VERTICAL_LAYERS, build_far_lod_window, build_far_lod_window_layered,
    build_far_lod_window_with_cache, build_far_lod_window_with_cache_layered,
    build_far_lod_window_with_cache_layered_lit, far_lod_budget_usage,
    far_lod_budget_usage_layered, far_lod_chunk_edits_affect_far, near_block_bounds,
    refresh_far_lod_after_edits, refresh_far_lod_after_edits_layered,
    refresh_far_lod_after_edits_layered_lit, select_far_macro_chunks,
    select_far_macro_chunks_layered,
};
pub use frame_loop::{
    AdaptiveQualityPidController, FrameLoop, FrameWork, snap_frame_delta_to_refresh_rate,
};
mod streaming;
mod terrain_archive;
pub mod terrain_session;
pub use streaming::{
    PersistenceError, RebuildBatchOutcome, RebuildSubmitError, RebuildWorkerPool, WorldPersistence,
    apply_wal_recovery,
};
pub use terrain_archive::{TerrainArchive, TerrainArchiveError, TerrainArchiveLimits};
mod time;
pub use time::{SimulationClock, TimeDrop, TimeFrame};

use std::collections::BTreeMap;
pub use voxy_lighting::LightVolume;

use voxy_core::{ChunkPos, TickId, WorldEpoch};

pub use bootstrap::{
    BootstrapChunk, BootstrapError, BootstrapScene, BootstrapTerrainSource, GeneratedTerrainWindow,
    MAX_BOOTSTRAP_RADIUS, MAX_TERRAIN_HALO_CHUNKS, MAX_TERRAIN_LAYERS, MAX_TERRAIN_WINDOW_CHUNKS,
    PreparedTerrainWindow, build_bootstrap_mesh, build_bootstrap_scene, build_generated_scene,
    build_procedural_scene, build_streamable_generated_scene,
    build_streamable_generated_scene_layered, build_vertical_procedural_scene,
    extract_chunk_neighborhood, incremental_rebuild_positions, invalidated_derived_chunks,
    rebuild_bootstrap_chunks, rebuild_chunks_from_snapshots,
    rebuild_vertical_chunks_from_snapshots, validate_terrain_window,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum JobClass {
    SimulationCritical,
    Visible,
    Prefetch,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CompletionKey {
    pub class: JobClass,
    pub chunk: ChunkPos,
    pub ticket: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Completion<T> {
    pub world_epoch: WorldEpoch,
    pub key: CompletionKey,
    pub value: T,
}

/// Pending results are applied only at an explicit barrier and in canonical order.
#[derive(Debug)]
pub struct BarrierQueue<T> {
    world_epoch: WorldEpoch,
    pending: BTreeMap<CompletionKey, T>,
}

impl<T> BarrierQueue<T> {
    #[must_use]
    pub fn new(world_epoch: WorldEpoch) -> Self {
        Self {
            world_epoch,
            pending: BTreeMap::new(),
        }
    }

    /// Epoch to attach to newly dispatched jobs.
    #[must_use]
    pub const fn world_epoch(&self) -> WorldEpoch {
        self.world_epoch
    }

    /// Starts a new world generation and discards pending old-world results.
    /// Late completions carrying the previous epoch will be rejected by `push`.
    /// Returns `None` on epoch exhaustion, preserving both epoch and results.
    pub fn advance_epoch(&mut self) -> Option<WorldEpoch> {
        let next = self.world_epoch.checked_next()?;
        self.pending.clear();
        self.world_epoch = next;
        Some(next)
    }

    /// Returns false for stale epochs or duplicate keys.
    pub fn push(&mut self, completion: Completion<T>) -> bool {
        if completion.world_epoch != self.world_epoch {
            return false;
        }
        match self.pending.entry(completion.key) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(completion.value);
                true
            }
            std::collections::btree_map::Entry::Occupied(_) => false,
        }
    }

    pub fn drain_barrier(&mut self, max_count: usize) -> Vec<(CompletionKey, T)> {
        let count = max_count.min(self.pending.len());
        (0..count)
            .filter_map(|_| self.pending.pop_first())
            .collect()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActionFrame {
    pub tick: TickId,
    pub held_bits: u64,
    pub pressed_bits: u64,
    pub mouse_delta: [i32; 2],
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(ticket: u64, x: i64) -> CompletionKey {
        CompletionKey {
            class: JobClass::Visible,
            chunk: ChunkPos { x, y: 0, z: 0 },
            ticket,
        }
    }

    #[test]
    fn barrier_order_is_independent_of_arrival_order() {
        let epoch = WorldEpoch::new(1).unwrap();
        let inputs = [(key(9, 2), 20), (key(3, -1), 10), (key(1, 2), 15)];
        let mut forward = BarrierQueue::new(epoch);
        let mut reverse = BarrierQueue::new(epoch);
        for &(key, value) in &inputs {
            assert!(forward.push(Completion {
                world_epoch: epoch,
                key,
                value
            }));
        }
        for &(key, value) in inputs.iter().rev() {
            assert!(reverse.push(Completion {
                world_epoch: epoch,
                key,
                value
            }));
        }
        assert_eq!(
            forward.drain_barrier(usize::MAX),
            reverse.drain_barrier(usize::MAX)
        );
    }

    #[test]
    fn stale_epoch_and_duplicate_are_rejected() {
        let epoch = WorldEpoch::new(7).unwrap();
        let mut queue = BarrierQueue::new(epoch);
        let completion = Completion {
            world_epoch: epoch,
            key: key(1, 0),
            value: 5,
        };
        assert!(queue.push(completion.clone()));
        assert!(!queue.push(completion));
        assert!(!queue.push(Completion {
            world_epoch: WorldEpoch::new(6).unwrap(),
            key: key(2, 0),
            value: 6,
        }));
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn rejected_results_preserve_the_first_accepted_value() {
        let epoch = WorldEpoch::new(7).unwrap();
        let mut queue = BarrierQueue::new(epoch);
        let accepted_key = key(1, 0);
        assert!(queue.push(Completion {
            world_epoch: epoch,
            key: accepted_key,
            value: "accepted mesh",
        }));
        assert!(!queue.push(Completion {
            world_epoch: epoch,
            key: accepted_key,
            value: "duplicate mesh",
        }));
        assert!(!queue.push(Completion {
            world_epoch: WorldEpoch::new(6).unwrap(),
            key: accepted_key,
            value: "old scene mesh",
        }));
        assert_eq!(
            queue.drain_barrier(usize::MAX),
            vec![(accepted_key, "accepted mesh")]
        );
    }

    #[test]
    fn world_transition_discards_pending_and_rejects_late_jobs() {
        let old = WorldEpoch::new(7).unwrap();
        let mut queue = BarrierQueue::new(old);
        let job_key = key(1, 0);
        assert!(queue.push(Completion {
            world_epoch: old,
            key: job_key,
            value: "old mesh",
        }));
        let current = queue.advance_epoch().unwrap();
        assert_eq!(current.get(), 8);
        assert_eq!(queue.world_epoch(), current);
        assert!(queue.is_empty());
        assert!(!queue.push(Completion {
            world_epoch: old,
            key: job_key,
            value: "late mesh",
        }));
        assert!(queue.push(Completion {
            world_epoch: current,
            key: job_key,
            value: "new mesh",
        }));
        assert_eq!(queue.drain_barrier(1), vec![(job_key, "new mesh")]);
    }

    #[test]
    fn exhausted_epoch_preserves_pending_results() {
        let epoch = WorldEpoch::new(u64::MAX).unwrap();
        let mut queue = BarrierQueue::new(epoch);
        let job_key = key(1, 0);
        assert!(queue.push(Completion {
            world_epoch: epoch,
            key: job_key,
            value: 42,
        }));
        assert_eq!(queue.advance_epoch(), None);
        assert_eq!(queue.world_epoch(), epoch);
        assert_eq!(queue.drain_barrier(1), vec![(job_key, 42)]);
    }

    #[test]
    fn count_budget_leaves_remainder_for_next_barrier() {
        let epoch = WorldEpoch::new(1).unwrap();
        let mut queue = BarrierQueue::new(epoch);
        for ticket in 0..5 {
            assert!(queue.push(Completion {
                world_epoch: epoch,
                key: key(ticket, i64::try_from(ticket).unwrap()),
                value: ticket,
            }));
        }
        assert_eq!(queue.drain_barrier(2).len(), 2);
        assert_eq!(queue.len(), 3);
    }
}

pub use bootstrap::build_generated_scene_with_mesh_plants;

/// Deterministic 64-bit FNV-1a frame state digest for lockstep/replay desync detection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameStateDigest(u64);

impl Default for FrameStateDigest {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameStateDigest {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;

    #[must_use]
    pub const fn new() -> Self {
        Self(Self::OFFSET_BASIS)
    }

    pub const fn write_bytes(&mut self, bytes: &[u8]) {
        let mut i = 0;
        while i < bytes.len() {
            self.0 ^= bytes[i] as u64;
            self.0 = self.0.wrapping_mul(Self::PRIME);
            i += 1;
        }
    }

    pub const fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    #[must_use]
    pub const fn finish(self) -> u64 {
        self.0
    }
}

/// Computes a predictive chunk-prefetch offset `[dx, dy, dz]` (in 32-voxel chunks)
/// from player velocity (`m/s`) and `lookahead_s`, clamped to `[-max_chunk_offset, max_chunk_offset]`.
#[must_use]
pub fn velocity_lookahead_chunk_offset(
    velocity_m_s: [f32; 3],
    lookahead_s: f32,
    max_chunk_offset: i32,
) -> [i32; 3] {
    if !lookahead_s.is_finite() || lookahead_s <= 0.0 || max_chunk_offset <= 0 {
        return [0, 0, 0];
    }
    let cap = max_chunk_offset;
    let cap_f = cap as f32;
    velocity_m_s.map(|v| {
        if !v.is_finite() {
            0
        } else {
            let clamped = (v * lookahead_s / 32.0).round().clamp(-cap_f, cap_f);
            (clamped as i32).clamp(-cap, cap)
        }
    })
}

#[cfg(test)]
mod n8_runtime_tests {
    use super::*;

    #[test]
    fn frame_state_digest_and_velocity_lookahead_offset_are_deterministic() {
        let mut d1 = FrameStateDigest::new();
        d1.write_u64(42);
        d1.write_bytes(b"voxy");
        let mut d2 = FrameStateDigest::new();
        d2.write_u64(42);
        d2.write_bytes(b"voxy");
        assert_eq!(d1.finish(), d2.finish());

        let offset = velocity_lookahead_chunk_offset([64.0, 0.0, -96.0], 1.0, 2);
        assert_eq!(offset, [2, 0, -2]);
    }
}
