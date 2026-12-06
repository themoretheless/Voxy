//! Session-local backing store for edited chunks outside the resident terrain window.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, DirBuilder};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use voxy_core::ChunkPos;
use voxy_storage::{StoredChunk, decode_chunk, encode_chunk};
use voxy_world::{ChunkSnapshot, World};

use crate::BootstrapError;
use crate::bootstrap::terrain_window_positions;

#[derive(Debug, thiserror::Error)]
pub enum TerrainArchiveError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Codec(#[from] voxy_storage::CodecError),
    #[error(transparent)]
    Window(#[from] BootstrapError),
    #[error("terrain archive position mismatch at {0:?}")]
    PositionMismatch(ChunkPos),
    #[error("terrain archive revision mismatch at {0:?}")]
    RevisionMismatch(ChunkPos),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TerrainArchiveLimits {
    pub max_chunks: usize,
    pub max_bytes: usize,
}

impl Default for TerrainArchiveLimits {
    fn default() -> Self {
        Self {
            max_chunks: 16_384,
            max_bytes: 512 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Default)]
struct ArchiveInventory {
    sizes: BTreeMap<ChunkPos, usize>,
    lru: VecDeque<ChunkPos>,
    quota_evicted: BTreeSet<ChunkPos>,
    total_bytes: usize,
}

/// Stores edited chunks on disk and decodes only the requested terrain halo.
#[derive(Debug)]
pub struct TerrainArchive {
    directory: PathBuf,
    limits: TerrainArchiveLimits,
    inventory: Mutex<ArchiveInventory>,
}

impl TerrainArchive {
    /// Create an empty archive that is removed when its last owner drops it.
    ///
    /// # Errors
    /// Returns an error if the temporary directory cannot be created.
    pub fn new() -> io::Result<Self> {
        Self::with_limits(TerrainArchiveLimits::default())
    }

    /// Create an empty archive with explicit chunk and byte quotas.
    ///
    /// # Errors
    /// Returns an error if the temporary directory cannot be created.
    pub fn with_limits(limits: TerrainArchiveLimits) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let serial = NEXT.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "voxy-terrain-{}-{timestamp}-{serial}",
            std::process::id()
        ));
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt as _;
            let mut builder = DirBuilder::new();
            builder.mode(0o700);
            builder
        };
        #[cfg(not(unix))]
        let builder = DirBuilder::new();
        builder.create(&directory)?;
        Ok(Self {
            directory,
            limits,
            inventory: Mutex::new(ArchiveInventory::default()),
        })
    }

    /// Read archived edits in the requested window that are absent from the live world.
    ///
    /// # Errors
    /// Returns invalid window geometry, storage failures or invalid chunk data.
    pub fn load_window(
        &self,
        world: &World,
        center: ChunkPos,
        radius: i32,
    ) -> Result<BTreeMap<ChunkPos, ChunkSnapshot>, TerrainArchiveError> {
        let (_, halo) = terrain_window_positions(center, radius)?;
        let mut snapshots = BTreeMap::new();
        for pos in halo {
            let Some(revision) = world.unloaded_chunk_revision(pos) else {
                continue;
            };
            if self
                .inventory
                .lock()
                .is_ok_and(|inv| inv.quota_evicted.contains(&pos))
            {
                continue;
            }
            let bytes = match fs::read(self.chunk_path(pos)) {
                Ok(bytes) => bytes,
                // The chunk may have been evicted by the byte/chunk quota, or its
                // eviction tombstone may have been trimmed. A missing file means there
                // is nothing to restore for this position; it must not abort the whole
                // window, which would stop streaming for the session.
                Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
                Err(err) => return Err(err.into()),
            };
            if let Ok(mut inv) = self.inventory.lock() {
                inv.lru.push_back(pos);
                // Cancelled window preparations never reach `save_evictions`, so bound
                // the recency list here as well instead of only during quota trimming.
                let max_entries = self.limits.max_chunks.max(1).saturating_mul(4);
                if inv.lru.len() > max_entries {
                    let ArchiveInventory { lru, sizes, .. } = &mut *inv;
                    lru.retain(|candidate| sizes.contains_key(candidate));
                }
            }
            let chunk = decode_chunk(&bytes, world.registry())?;
            if chunk.pos != pos {
                return Err(TerrainArchiveError::PositionMismatch(pos));
            }
            if chunk.revision != revision {
                return Err(TerrainArchiveError::RevisionMismatch(pos));
            }
            snapshots.insert(
                pos,
                ChunkSnapshot {
                    pos,
                    revision: chunk.revision,
                    data: Arc::new(chunk.data),
                },
            );
        }
        Ok(snapshots)
    }

    /// Save edits before publishing eviction. The live world remains authoritative
    /// for resident chunks even if a later write or publication fails.
    ///
    /// # Errors
    /// Returns a codec or filesystem failure.
    pub fn save_evictions(
        &self,
        world: &World,
        snapshots: &[ChunkSnapshot],
    ) -> Result<(), TerrainArchiveError> {
        static NEXT_TMP: AtomicU64 = AtomicU64::new(1);
        let max_chunks = self.limits.max_chunks.max(1);
        let max_bytes = self.limits.max_bytes.max(4096);
        for snapshot in snapshots {
            let chunk = StoredChunk {
                pos: snapshot.pos,
                revision: snapshot.revision,
                data: (*snapshot.data).clone(),
            };
            let bytes = encode_chunk(&chunk, world.registry())?;
            let encoded_len = bytes.len();
            if encoded_len > max_bytes {
                return Err(TerrainArchiveError::Io(io::Error::new(
                    io::ErrorKind::FileTooLarge,
                    "encoded chunk exceeds terrain archive byte quota",
                )));
            }
            let path = self.chunk_path(snapshot.pos);
            let nonce = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
            let staging = self.directory.join(format!(
                ".{}_{}_{}.tmp-{nonce}",
                snapshot.pos.x, snapshot.pos.y, snapshot.pos.z
            ));
            fs::write(&staging, bytes)?;
            if let Err(err) = fs::rename(&staging, &path) {
                let _ = fs::remove_file(&staging);
                return Err(TerrainArchiveError::Io(err));
            }
            if let Ok(mut inv) = self.inventory.lock() {
                inv.quota_evicted.remove(&snapshot.pos);
                if let Some(prev) = inv.sizes.insert(snapshot.pos, encoded_len) {
                    inv.total_bytes = inv.total_bytes.saturating_sub(prev);
                }
                inv.total_bytes = inv.total_bytes.saturating_add(encoded_len);
                inv.lru.push_back(snapshot.pos);
                while inv.sizes.len() > max_chunks || inv.total_bytes > max_bytes {
                    let Some(victim) = inv.lru.pop_front() else {
                        break;
                    };
                    if victim == snapshot.pos {
                        continue;
                    }
                    if let Some(removed_len) = inv.sizes.get(&victim).copied() {
                        match fs::remove_file(self.chunk_path(victim)) {
                            Ok(()) => {}
                            // Already gone; the tombstone is still required so a later
                            // window load does not treat the chunk as archived.
                            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                            // The file cannot be evicted right now: keep it accounted so
                            // a later pass retries instead of marking it absent.
                            Err(_) => continue,
                        }
                        inv.sizes.remove(&victim);
                        inv.total_bytes = inv.total_bytes.saturating_sub(removed_len);
                        inv.quota_evicted.insert(victim);
                        if inv.quota_evicted.len() > max_chunks.saturating_mul(2)
                            && let Some(&first) = inv.quota_evicted.iter().next()
                        {
                            inv.quota_evicted.remove(&first);
                        }
                    }
                }
                if inv.lru.len() > max_chunks.saturating_mul(2) {
                    let ArchiveInventory { sizes, lru, .. } = &mut *inv;
                    lru.retain(|pos| sizes.contains_key(pos));
                }
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn contains_chunk(&self, pos: ChunkPos) -> bool {
        self.inventory.lock().map_or_else(
            |_| self.chunk_path(pos).is_file(),
            |inv| inv.sizes.contains_key(&pos),
        )
    }

    fn chunk_path(&self, pos: ChunkPos) -> PathBuf {
        self.directory
            .join(format!("{}_{}_{}.chunk", pos.x, pos.y, pos.z))
    }
}

impl Drop for TerrainArchive {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_core::{CHUNK_EDGE, CancelToken, VoxelPos};
    use voxy_world::{
        EditSource, EditTxn, ProceduralTerrainGenerator, ResourceKey, VoxelView, VoxelWrite,
    };

    #[test]
    fn edited_chunks_round_trip_across_repeated_window_evictions() {
        let (scene, source) =
            crate::build_streamable_generated_scene(19, 0, true, |palette, water| {
                Ok(Box::new(ProceduralTerrainGenerator::new(palette, water)))
            })
            .unwrap();
        let mut world = scene.world;
        let archive = TerrainArchive::new().unwrap();
        let cancel = CancelToken::new();
        let stone = world
            .registry()
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        let air = world
            .registry()
            .find(&ResourceKey::parse("voxy:air").unwrap())
            .unwrap();
        let mut expected = BTreeMap::new();
        for (epoch, x) in [0, 3, 6, 9, 6, 3, 0, 3, 6, 9, 6, 3, 0]
            .into_iter()
            .enumerate()
        {
            let center = ChunkPos { x, ..scene.anchor };
            let retained = archive.load_window(&world, center, 0).unwrap();
            let prepared = source
                .prepare_window(&world, &retained, center, 0, epoch as u64 + 1, &cancel)
                .unwrap();
            assert_eq!(prepared.world.resident_chunk_positions().count(), 27);
            if let Some((revision, data)) = expected.get(&center) {
                assert_eq!(prepared.restored, [center]);
                let restored = prepared.world.chunk(center).unwrap();
                assert!(restored.revision > *revision);
                assert_eq!(&restored.data, data);
            } else {
                assert!(prepared.restored.is_empty());
            }
            archive
                .save_evictions(&prepared.world, &prepared.evicted)
                .unwrap();
            world = prepared.world;
            let pos = VoxelPos {
                x: x * CHUNK_EDGE,
                y: 31,
                z: 0,
            };
            let (_, local) = voxy_core::split_voxel(pos);
            let before = world.chunk(center).unwrap();
            let block = if before.data.blocks.get(local.index()) == stone {
                air
            } else {
                stone
            };
            world
                .commit(EditTxn {
                    source: EditSource::Editor,
                    expected: vec![],
                    writes: vec![VoxelWrite { pos, block }],
                })
                .unwrap();
            let snapshot = world.chunk(center).unwrap();
            assert!(snapshot.revision > before.revision);
            expected.insert(center, (snapshot.revision, snapshot.data));
        }
    }

    #[test]
    fn quota_evicted_chunks_do_not_fail_a_later_window_load() {
        let (scene, source) =
            crate::build_streamable_generated_scene(23, 0, true, |palette, water| {
                Ok(Box::new(ProceduralTerrainGenerator::new(palette, water)))
            })
            .unwrap();
        let world = scene.world;
        let origin = scene.anchor;
        let archive = TerrainArchive::with_limits(TerrainArchiveLimits {
            max_chunks: 1,
            max_bytes: 1 << 20,
        })
        .unwrap();
        let cancel = CancelToken::new();
        let retained = archive.load_window(&world, origin, 1).unwrap();
        let first = source
            .prepare_window(&world, &retained, origin, 1, 1, &cancel)
            .unwrap();
        let stone = first
            .world
            .registry()
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        let air = first
            .world
            .registry()
            .find(&ResourceKey::parse("voxy:air").unwrap())
            .unwrap();
        let mut world = first.world;
        // Eviction snapshots are produced for edited chunks only, so edit several.
        let edited: Vec<ChunkPos> = world
            .resident_chunk_positions()
            .filter(|pos| pos.y == origin.y)
            .take(4)
            .collect();
        assert_eq!(edited.len(), 4, "needs four editable resident chunks");
        for &chunk in &edited {
            let pos = VoxelPos {
                x: chunk.x * CHUNK_EDGE + 1,
                y: origin.y * CHUNK_EDGE + 31,
                z: chunk.z * CHUNK_EDGE + 1,
            };
            let (_, local) = voxy_core::split_voxel(pos);
            let before = world.chunk(chunk).unwrap();
            let block = if before.data.blocks.get(local.index()) == stone {
                air
            } else {
                stone
            };
            world
                .commit(EditTxn {
                    source: EditSource::Editor,
                    expected: vec![],
                    writes: vec![VoxelWrite { pos, block }],
                })
                .unwrap();
        }
        // Walking far away evicts the edited chunks; the one-chunk archive quota then
        // removes most archived files and trims the oldest eviction tombstones.
        let moved = ChunkPos {
            x: origin.x + 100,
            ..origin
        };
        let retained = archive.load_window(&world, moved, 1).unwrap();
        let second = source
            .prepare_window(&world, &retained, moved, 1, 2, &cancel)
            .unwrap();
        assert!(
            second.evicted.len() >= 4,
            "evicted {}",
            second.evicted.len()
        );
        archive
            .save_evictions(&second.world, &second.evicted)
            .unwrap();
        // Returning must skip quota-evicted and tombstone-trimmed chunks instead of
        // aborting the window: a failure here stops terrain streaming for the session.
        let reloaded = archive
            .load_window(&second.world, origin, 1)
            .expect("quota-evicted chunks must not abort the window load");
        assert!(reloaded.len() <= 1, "reloaded {}", reloaded.len());
    }
}
