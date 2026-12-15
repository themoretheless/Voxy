//! Session-local backing store for edited chunks outside the resident terrain window.

use std::collections::{BTreeMap, VecDeque};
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
    total_bytes: usize,
}

impl ArchiveInventory {
    fn touch(&mut self, pos: ChunkPos) {
        self.lru.retain(|old| *old != pos);
        self.lru.push_back(pos);
    }

    fn forget(&mut self, pos: ChunkPos) {
        if let Some(old) = self.sizes.remove(&pos) {
            self.total_bytes -= old;
            self.lru.retain(|candidate| *candidate != pos);
        }
    }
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
            // Keep file contents, recency and sizes in a single serial order.
            // Only committed files are readable, including after a quota eviction.
            let mut inv = self.lock()?;
            let Some(&size) = inv.sizes.get(&pos) else {
                continue;
            };
            let path = self.chunk_path(pos);
            let mut file = match fs::File::open(path) {
                Ok(file) => file,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    inv.forget(pos);
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            if file.metadata()?.len() != size as u64 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "terrain archive size mismatch",
                )
                .into());
            }
            let mut bytes = vec![0; size];
            io::Read::read_exact(&mut file, &mut bytes)?;
            let chunk = decode_chunk(&bytes, world.registry())?;
            if chunk.pos != pos {
                return Err(TerrainArchiveError::PositionMismatch(pos));
            }
            if chunk.revision != revision {
                return Err(TerrainArchiveError::RevisionMismatch(pos));
            }
            inv.touch(pos);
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
        let TerrainArchiveLimits {
            max_chunks,
            max_bytes,
        } = self.limits;
        for snapshot in snapshots {
            if world
                .unloaded_chunk_revision(snapshot.pos)
                .is_some_and(|rev| rev != snapshot.revision)
            {
                return Err(TerrainArchiveError::RevisionMismatch(snapshot.pos));
            }
            let chunk = StoredChunk {
                pos: snapshot.pos,
                revision: snapshot.revision,
                data: (*snapshot.data).clone(),
            };
            let bytes = encode_chunk(&chunk, world.registry())?;
            let encoded_len = bytes.len();
            if max_chunks == 0 || encoded_len > max_bytes {
                return Err(TerrainArchiveError::Io(io::Error::new(
                    io::ErrorKind::FileTooLarge,
                    "encoded chunk exceeds terrain archive quota",
                )));
            }
            let path = self.chunk_path(snapshot.pos);
            let nonce = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
            let staging = self.directory.join(format!(
                ".{}_{}_{}.tmp-{nonce}",
                snapshot.pos.x, snapshot.pos.y, snapshot.pos.z
            ));
            let mut inv = self.lock()?;
            let old = inv.sizes.get(&snapshot.pos).copied();
            // Keep the previous file until its complete replacement is ready.
            // A single private staging file may coexist with committed bytes.
            let mut file = fs::File::create_new(&staging)?;
            let written = io::Write::write_all(&mut file, &bytes);
            drop(file);
            let publish = written.and_then(|()| {
                while inv.sizes.len() - usize::from(old.is_some()) >= max_chunks
                    || inv.total_bytes - old.unwrap_or(0) > max_bytes - encoded_len
                {
                    let victim = inv
                        .lru
                        .iter()
                        .copied()
                        .find(|&v| v != snapshot.pos)
                        .ok_or_else(|| {
                            io::Error::other("terrain archive recency index is incomplete")
                        })?;
                    match fs::remove_file(self.chunk_path(victim)) {
                        Ok(()) => (),
                        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                        Err(e) => return Err(e),
                    }
                    inv.forget(victim);
                }
                fs::rename(&staging, &path)
            });
            if let Err(err) = publish {
                let _ = fs::remove_file(staging);
                return Err(err.into());
            }
            inv.forget(snapshot.pos);
            inv.sizes.insert(snapshot.pos, encoded_len);
            inv.total_bytes += encoded_len;
            inv.lru.push_back(snapshot.pos);
        }
        Ok(())
    }

    fn lock(&self) -> io::Result<std::sync::MutexGuard<'_, ArchiveInventory>> {
        self.inventory
            .lock()
            .map_err(|_| io::Error::other("terrain archive inventory poisoned"))
    }

    /// Committed file count and encoded bytes. The temporary write is serialized
    /// with readers and does not count as part of the published archive.
    pub fn committed_usage(&self) -> io::Result<(usize, usize)> {
        let inv = self.lock()?;
        Ok((inv.sizes.len(), inv.total_bytes))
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
        // removes most archived files and retires their recency entries.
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
        // Returning must skip quota-evicted chunks instead of
        // aborting the window: a failure here stops terrain streaming for the session.
        let reloaded = archive
            .load_window(&second.world, origin, 1)
            .expect("quota-evicted chunks must not abort the window load");
        assert!(reloaded.len() <= 1, "reloaded {}", reloaded.len());
    }
    fn archive_world() -> World {
        crate::build_bootstrap_scene(23, 0).unwrap().world
    }

    #[test]
    fn repeated_window_loads_and_rewrites_keep_one_lru_entry_per_chunk() {
        let mut world = archive_world();
        let archive = TerrainArchive::with_limits(TerrainArchiveLimits {
            max_chunks: 2,
            max_bytes: 1 << 20,
        })
        .unwrap();
        let [a, b, c] = [-1, 0, 1].map(|x| world.unload_chunk(ChunkPos { x, y: 0, z: 0 }).unwrap());
        archive
            .save_evictions(&world, &[a.clone(), b.clone()])
            .unwrap();
        let center = ChunkPos { x: -2, ..a.pos };
        for _ in 0..24 {
            let loaded = archive.load_window(&world, center, 0).unwrap();
            assert_eq!(loaded[&a.pos].data, a.data);
            archive
                .save_evictions(&world, std::slice::from_ref(&a))
                .unwrap();
        }
        assert_eq!(archive.inventory.lock().unwrap().lru.len(), 2);
        archive
            .save_evictions(&world, std::slice::from_ref(&c))
            .unwrap();
        assert!(archive.contains_chunk(a.pos));
        assert!(!archive.contains_chunk(b.pos));
        assert!(archive.contains_chunk(c.pos));
    }

    #[test]
    fn an_explicit_minuscule_archive_quota_is_not_rounded_up() {
        let mut world = archive_world();
        let pos = ChunkPos { x: 0, y: -1, z: 0 };
        let snapshot = world.unload_chunk(pos).unwrap();
        for (max_chunks, max_bytes) in [(1, 1), (0, 1 << 20)] {
            let archive = TerrainArchive::with_limits(TerrainArchiveLimits {
                max_chunks,
                max_bytes,
            })
            .unwrap();
            assert!(
                archive
                    .save_evictions(&world, std::slice::from_ref(&snapshot))
                    .is_err()
            );
            assert!(!archive.contains_chunk(pos));
            assert_eq!(fs::read_dir(&archive.directory).unwrap().count(), 0);
        }
    }
    #[test]
    fn overwrite_and_reopen_charge_only_latest_bytes_and_check_exact_boundary() {
        let mut world = archive_world();
        let pos = ChunkPos { x: -1, y: 0, z: 0 };
        let first = world.unload_chunk(pos).unwrap();
        let archive = TerrainArchive::new().unwrap();
        archive
            .save_evictions(&world, std::slice::from_ref(&first))
            .unwrap();
        let first_size = fs::metadata(archive.chunk_path(pos)).unwrap().len() as usize;
        assert_eq!(archive.committed_usage().unwrap(), (1, first_size));
        world.restore_chunk(&first).unwrap();
        let p = VoxelPos { x: -1, y: 28, z: 4 };
        let stone = world
            .registry()
            .find(&ResourceKey::parse("voxy:stone").unwrap())
            .unwrap();
        let block = if first.data.blocks.get(voxy_core::split_voxel(p).1.index()) == stone {
            voxy_world::BlockStateId::AIR
        } else {
            stone
        };
        world
            .commit(EditTxn {
                source: EditSource::Player(5),
                expected: vec![],
                writes: vec![VoxelWrite { pos: p, block }],
            })
            .unwrap();
        let second = world.unload_chunk(pos).unwrap();
        archive
            .save_evictions(&world, std::slice::from_ref(&second))
            .unwrap();
        let size = fs::metadata(archive.chunk_path(pos)).unwrap().len() as usize;
        assert_eq!(archive.committed_usage().unwrap(), (1, size));
        assert!(
            matches!(archive.save_evictions(&world,std::slice::from_ref(&first)),Err(TerrainArchiveError::RevisionMismatch(p)) if p==pos)
        );
        let loaded = archive.load_window(&world, pos, 0).unwrap();
        assert_eq!(loaded[&pos].data, second.data);
        assert_eq!(loaded[&pos].revision, second.revision);
        for cap in [size - 1, size] {
            let checked = TerrainArchive::with_limits(TerrainArchiveLimits {
                max_chunks: 1,
                max_bytes: cap,
            })
            .unwrap();
            let ok = checked
                .save_evictions(&world, std::slice::from_ref(&second))
                .is_ok();
            assert_eq!(ok, cap == size);
            assert_eq!(
                checked.committed_usage().unwrap(),
                if ok { (1, size) } else { (0, 0) }
            );
        }
        fs::remove_file(archive.chunk_path(pos)).unwrap();
        assert!(archive.load_window(&world, pos, 0).unwrap().is_empty());
        assert_eq!(archive.committed_usage().unwrap(), (0, 0));
    }

    #[test]
    fn failed_quota_removal_keeps_the_victim_accounted_and_allows_retry() {
        let mut world = archive_world();
        let [a, b] = [-1, 0].map(|x| world.unload_chunk(ChunkPos { x, y: 0, z: 0 }).unwrap());
        let archive = TerrainArchive::with_limits(TerrainArchiveLimits {
            max_chunks: 1,
            max_bytes: 1 << 20,
        })
        .unwrap();
        archive
            .save_evictions(&world, std::slice::from_ref(&a))
            .unwrap();
        let before = archive.committed_usage().unwrap();
        let path = archive.chunk_path(a.pos);
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(
            archive
                .save_evictions(&world, std::slice::from_ref(&b))
                .is_err()
        );
        assert_eq!(archive.committed_usage().unwrap(), before);
        assert_eq!(fs::read_dir(&archive.directory).unwrap().count(), 1);
        assert!(!archive.contains_chunk(b.pos));
        fs::remove_dir(path).unwrap();
        archive
            .save_evictions(&world, std::slice::from_ref(&b))
            .unwrap();
        assert!(archive.contains_chunk(b.pos));
        assert!(!archive.contains_chunk(a.pos));
    }
}
