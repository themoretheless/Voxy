use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use voxy_core::{ByteReader, ByteWriter, ChunkPos};
use voxy_world::BlockRegistry;

use crate::codec::checksum;
use crate::{CodecError, StoredChunk, WalCursor, decode_chunk, encode_chunk};

const REGION_EDGE: i64 = 8;
const REGION_SLOTS: usize = 8 * 8 * 8;
const FILE_MAGIC: &[u8; 4] = b"VREG";
const FRAME_MAGIC: &[u8; 4] = b"RCP1";
const VERSION: u16 = 1;
const HEADER_LEN: usize = 36;
const MAX_FRAME: usize = 64 * 1024 * 1024;
const MAX_FILE: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RegionPos {
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct RegionEntry {
    chunk: StoredChunk,
    last_commit: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegionCheckpoint {
    pub through: WalCursor,
    pub revisions: Box<[(ChunkPos, voxy_world::ChunkRevision)]>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegionRecovery {
    pub valid_bytes: u64,
    pub discarded_tail: bool,
    pub checkpoint_through: Option<WalCursor>,
    pub chunk_count: usize,
}

#[derive(Debug)]
pub struct RegionStore {
    path: PathBuf,
    file: File,
    region: RegionPos,
    entries: BTreeMap<u16, RegionEntry>,
    cursor: u64,
    checkpoint_through: Option<WalCursor>,
}

impl RegionStore {
    /// Opens one region file, recovers complete checkpoint frames and truncates an invalid tail.
    ///
    /// # Errors
    ///
    /// Returns format, corruption, codec or I/O errors.
    pub fn open(
        path: impl AsRef<Path>,
        region: RegionPos,
        registry: &BlockRegistry,
    ) -> Result<(Self, RegionRecovery), RegionError> {
        let path = path.as_ref();
        let (entries, recovery) = recover(path, region, registry)?;
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(path)?;
        if recovery.valid_bytes == 0 {
            let header = encode_header(region);
            file.write_all(&header)?;
            file.sync_all()?;
        } else if recovery.discarded_tail {
            file.set_len(recovery.valid_bytes)?;
            file.sync_all()?;
        }
        let cursor = if recovery.valid_bytes == 0 {
            u64::try_from(HEADER_LEN).map_err(|_| RegionError::FileTooLarge)?
        } else {
            recovery.valid_bytes
        };
        file.seek(SeekFrom::Start(cursor))?;
        Ok((
            Self {
                path: path.to_path_buf(),
                file,
                region,
                entries,
                cursor,
                checkpoint_through: recovery.checkpoint_through,
            },
            RegionRecovery {
                valid_bytes: cursor,
                ..recovery
            },
        ))
    }

    #[must_use]
    pub fn load(&self, pos: ChunkPos) -> Option<StoredChunk> {
        let (region, slot) = split_region(pos);
        (region == self.region)
            .then(|| self.entries.get(&slot).map(|entry| entry.chunk.clone()))
            .flatten()
    }

    #[must_use]
    pub const fn checkpoint_through(&self) -> Option<WalCursor> {
        self.checkpoint_through
    }

    /// Atomically appends a complete multi-chunk checkpoint frame and durability barrier.
    ///
    /// # Errors
    ///
    /// Rejects wrong-region chunks, duplicates, revision rollback, oversized frames and I/O.
    pub fn checkpoint(
        &mut self,
        chunks: &[(StoredChunk, u64)],
        through: WalCursor,
        registry: &BlockRegistry,
    ) -> Result<RegionCheckpoint, RegionError> {
        if chunks.is_empty() || chunks.len() > REGION_SLOTS {
            return Err(RegionError::InvalidChunkCount(chunks.len()));
        }
        if self
            .checkpoint_through
            .is_some_and(|cursor| cursor > through)
        {
            return Err(RegionError::CheckpointRollback);
        }
        let mut slots = BTreeSet::new();
        let mut staged = Vec::with_capacity(chunks.len());
        for (chunk, last_commit) in chunks {
            let (region, slot) = split_region(chunk.pos);
            if region != self.region {
                return Err(RegionError::WrongRegion {
                    expected: self.region,
                    actual: region,
                });
            }
            if !slots.insert(slot) {
                return Err(RegionError::DuplicateSlot(slot));
            }
            let candidate = RegionEntry {
                chunk: chunk.clone(),
                last_commit: *last_commit,
            };
            if let Some(old) = self.entries.get(&slot)
                && (old.chunk.revision > chunk.revision
                    || (old.chunk.revision == chunk.revision && old != &candidate))
            {
                return Err(RegionError::RevisionConflict(chunk.pos));
            }
            staged.push((slot, chunk.clone(), *last_commit));
        }
        staged.sort_by_key(|(slot, _, _)| *slot);
        let frame = encode_frame(&staged, through, registry)?;
        let frame_len = u64::try_from(frame.len()).map_err(|_| RegionError::FrameTooLarge)?;
        if self.cursor.saturating_add(frame_len) > MAX_FILE {
            return Err(RegionError::FileTooLarge);
        }
        self.file.write_all(&frame)?;
        self.file.sync_data()?;
        self.cursor += frame_len;
        self.checkpoint_through = Some(through);
        for (slot, chunk, last_commit) in &staged {
            self.entries.insert(
                *slot,
                RegionEntry {
                    chunk: chunk.clone(),
                    last_commit: *last_commit,
                },
            );
        }
        Ok(RegionCheckpoint {
            through,
            revisions: staged
                .iter()
                .map(|(_, chunk, _)| (chunk.pos, chunk.revision))
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        })
    }

    /// Executes the stronger metadata durability barrier used by clean shutdown.
    ///
    /// # Errors
    ///
    /// Returns the platform I/O failure.
    pub fn sync_all(&self) -> Result<(), RegionError> {
        self.file.sync_all().map_err(RegionError::Io)
    }

    /// Rewrites the region file in place with a single consolidated checkpoint frame
    /// containing only the latest revision of each active chunk slot (`Vacuum`).
    ///
    /// Returns `(before_bytes, after_bytes)`.
    ///
    /// # Errors
    ///
    /// Returns codec or I/O errors if encoding or syncing fails.
    pub fn vacuum(&mut self, registry: &BlockRegistry) -> Result<(u64, u64), RegionError> {
        let before = self.cursor;
        let Some(through) = self.checkpoint_through else {
            return Ok((before, before));
        };
        if self.entries.is_empty() {
            return Ok((before, before));
        }
        let staged: Vec<(u16, StoredChunk, u64)> = self
            .entries
            .iter()
            .map(|(&slot, entry)| (slot, entry.chunk.clone(), entry.last_commit))
            .collect();
        let header = encode_header(self.region);
        let frame = encode_frame(&staged, through, registry)?;
        let after = u64::try_from(header.len().saturating_add(frame.len()))
            .map_err(|_| RegionError::FrameTooLarge)?;
        if after > MAX_FILE {
            return Err(RegionError::FileTooLarge);
        }
        static NEXT_VACUUM: AtomicU64 = AtomicU64::new(1);
        let serial = NEXT_VACUUM.fetch_add(1, Ordering::Relaxed);
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let stem = self
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("region.vxr");
        let staging = parent.join(format!(
            ".{stem}.vacuum-{}-{serial}.tmp",
            std::process::id()
        ));
        let mut staged_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staging)?;
        let write_res = (|| -> Result<(), std::io::Error> {
            staged_file.write_all(&header)?;
            staged_file.write_all(&frame)?;
            staged_file.sync_all()?;
            drop(staged_file);
            std::fs::rename(&staging, &self.path)?;
            #[cfg(unix)]
            if let Ok(dir) = File::open(parent) {
                let _ = dir.sync_all();
            }
            Ok(())
        })();
        if let Err(err) = write_res {
            let _ = std::fs::remove_file(&staging);
            return Err(RegionError::Io(err));
        }
        let mut reopened = OpenOptions::new()
            .read(true)
            .write(true)
            .truncate(false)
            .open(&self.path)?;
        reopened.seek(SeekFrom::Start(after))?;
        self.file = reopened;
        self.cursor = after;
        Ok((before, after))
    }

    /// Estimates the storage fragmentation ratio in `[0.0, 1.0)` of the region file
    /// (`0.0` when only the latest checkpoint frames exist, approaching `1.0` as superseded
    /// historical frames accumulate) so background compaction (`vacuum`) can be scheduled.
    #[must_use]
    pub fn fragmentation_ratio(&self, registry: &BlockRegistry) -> f64 {
        let total = self.cursor.saturating_sub(HEADER_LEN as u64);
        if total == 0 || self.entries.is_empty() {
            return 0.0;
        }
        let Some(through) = self.checkpoint_through else {
            return 0.0;
        };
        let staged: Vec<(u16, StoredChunk, u64)> = self
            .entries
            .iter()
            .map(|(&slot, entry)| (slot, entry.chunk.clone(), entry.last_commit))
            .collect();
        let Ok(live_frame) = encode_frame(&staged, through, registry) else {
            return 0.0;
        };
        let live = live_frame.len() as u64;
        if live >= total {
            0.0
        } else {
            ((total - live) as f64 / total as f64).clamp(0.0, 1.0)
        }
    }
}

#[must_use]
pub fn split_region(pos: ChunkPos) -> (RegionPos, u16) {
    let region = RegionPos {
        x: pos.x.div_euclid(REGION_EDGE),
        y: pos.y.div_euclid(REGION_EDGE),
        z: pos.z.div_euclid(REGION_EDGE),
    };
    let lx = u16::try_from(pos.x.rem_euclid(REGION_EDGE)).unwrap_or_default();
    let ly = u16::try_from(pos.y.rem_euclid(REGION_EDGE)).unwrap_or_default();
    let lz = u16::try_from(pos.z.rem_euclid(REGION_EDGE)).unwrap_or_default();
    let slot = lx + 8 * (lz + 8 * ly);
    (region, slot)
}

fn recover(
    path: &Path,
    region: RegionPos,
    registry: &BlockRegistry,
) -> Result<(BTreeMap<u16, RegionEntry>, RegionRecovery), RegionError> {
    if !path.exists() {
        return Ok((
            BTreeMap::new(),
            RegionRecovery {
                valid_bytes: 0,
                discarded_tail: false,
                checkpoint_through: None,
                chunk_count: 0,
            },
        ));
    }
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    if length > MAX_FILE {
        return Err(RegionError::FileTooLarge);
    }
    let mut bytes =
        Vec::with_capacity(usize::try_from(length).map_err(|_| RegionError::FileTooLarge)?);
    file.read_to_end(&mut bytes)?;
    if bytes.len() < HEADER_LEN {
        return Err(RegionError::InvalidHeader);
    }
    decode_header(&bytes[..HEADER_LEN], region)?;
    let mut entries: BTreeMap<u16, RegionEntry> = BTreeMap::new();
    let mut offset = HEADER_LEN;
    let mut checkpoint_through = None;
    while bytes.len().saturating_sub(offset) >= 12 {
        if bytes.get(offset..offset + 4) != Some(FRAME_MAGIC.as_slice()) {
            return Err(CodecError::BadMagic.into());
        }
        let payload_len = usize::try_from(u32::from_le_bytes(
            bytes[offset + 4..offset + 8]
                .try_into()
                .map_err(|_| RegionError::Truncated)?,
        ))
        .map_err(|_| RegionError::FrameTooLarge)?;
        if payload_len > MAX_FRAME {
            return Err(RegionError::FrameTooLarge);
        }
        let Some(end) = offset
            .checked_add(8)
            .and_then(|value| value.checked_add(payload_len))
            .and_then(|value| value.checked_add(4))
        else {
            return Err(RegionError::FileTooLarge);
        };
        let Some(frame) = bytes.get(offset..end) else {
            break;
        };
        let expected = u32::from_le_bytes(
            frame[frame.len() - 4..]
                .try_into()
                .map_err(|_| RegionError::Truncated)?,
        );
        if checksum(&frame[..frame.len() - 4]) != expected {
            return Err(CodecError::ChecksumMismatch.into());
        }
        let (through, decoded) = decode_frame(&frame[8..8 + payload_len], region, registry)?;
        if checkpoint_through.is_some_and(|old: WalCursor| old > through) {
            return Err(RegionError::CheckpointRollback);
        }
        for (slot, entry) in decoded {
            if let Some(old) = entries.get(&slot)
                && (old.chunk.revision > entry.chunk.revision
                    || (old.chunk.revision == entry.chunk.revision && old != &entry))
            {
                return Err(RegionError::RevisionConflict(entry.chunk.pos));
            }
            entries.insert(slot, entry);
        }
        checkpoint_through = Some(through);
        offset = end;
    }
    crate::codec::validate_partial_tail(&bytes[offset..], FRAME_MAGIC)?;
    Ok((
        entries,
        RegionRecovery {
            valid_bytes: u64::try_from(offset).map_err(|_| RegionError::FileTooLarge)?,
            discarded_tail: offset != bytes.len(),
            checkpoint_through,
            chunk_count: 0,
        },
    ))
    .map(|(entries, mut recovery)| {
        recovery.chunk_count = entries.len();
        (entries, recovery)
    })
}

fn encode_header(region: RegionPos) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(HEADER_LEN);
    let mut writer = ByteWriter::new(&mut bytes);
    writer.write_bytes(FILE_MAGIC);
    writer.write_u16_le(VERSION);
    writer.write_u16_le(0);
    writer.write_i64_le(region.x);
    writer.write_i64_le(region.y);
    writer.write_i64_le(region.z);
    let crc = checksum(writer.as_slice());
    writer.write_u32_le(crc);
    bytes
}

fn decode_header(bytes: &[u8], expected_region: RegionPos) -> Result<(), RegionError> {
    if bytes.get(..4) != Some(FILE_MAGIC.as_slice()) {
        return Err(RegionError::InvalidHeader);
    }
    if u16::from_le_bytes(
        bytes[4..6]
            .try_into()
            .map_err(|_| RegionError::InvalidHeader)?,
    ) != VERSION
    {
        return Err(RegionError::UnsupportedVersion);
    }
    let region = RegionPos {
        x: i64::from_le_bytes(
            bytes[8..16]
                .try_into()
                .map_err(|_| RegionError::InvalidHeader)?,
        ),
        y: i64::from_le_bytes(
            bytes[16..24]
                .try_into()
                .map_err(|_| RegionError::InvalidHeader)?,
        ),
        z: i64::from_le_bytes(
            bytes[24..32]
                .try_into()
                .map_err(|_| RegionError::InvalidHeader)?,
        ),
    };
    let expected_crc = u32::from_le_bytes(
        bytes[32..36]
            .try_into()
            .map_err(|_| RegionError::InvalidHeader)?,
    );
    if checksum(&bytes[..32]) != expected_crc {
        return Err(RegionError::ChecksumMismatch);
    }
    if region != expected_region {
        return Err(RegionError::WrongRegion {
            expected: expected_region,
            actual: region,
        });
    }
    Ok(())
}

fn encode_frame(
    entries: &[(u16, StoredChunk, u64)],
    through: WalCursor,
    registry: &BlockRegistry,
) -> Result<Vec<u8>, RegionError> {
    let mut payload_buf = Vec::new();
    let mut payload = ByteWriter::new(&mut payload_buf);
    payload.write_u16_le(VERSION);
    payload.write_u64_le(through.offset);
    payload.write_u16_le(
        u16::try_from(entries.len()).map_err(|_| RegionError::InvalidChunkCount(entries.len()))?,
    );
    for (slot, chunk, last_commit) in entries {
        payload.write_u16_le(*slot);
        payload.write_u64_le(*last_commit);
        let chunk = encode_chunk(chunk, registry)?;
        payload.write_u32_le(u32::try_from(chunk.len()).map_err(|_| RegionError::FrameTooLarge)?);
        payload.write_bytes(&chunk);
    }
    if payload.len() > MAX_FRAME {
        return Err(RegionError::FrameTooLarge);
    }
    let mut frame_buf = Vec::with_capacity(payload.len() + 12);
    let mut frame = ByteWriter::new(&mut frame_buf);
    frame.write_bytes(FRAME_MAGIC);
    frame.write_u32_le(u32::try_from(payload.len()).map_err(|_| RegionError::FrameTooLarge)?);
    frame.write_bytes(payload.as_slice());
    let crc = checksum(frame.as_slice());
    frame.write_u32_le(crc);
    Ok(frame_buf)
}

fn decode_frame(
    bytes: &[u8],
    region: RegionPos,
    registry: &BlockRegistry,
) -> Result<(WalCursor, Vec<(u16, RegionEntry)>), RegionError> {
    let mut reader = ByteReader::new(bytes);
    if reader.read_u16_le().map_err(|_| RegionError::Truncated)? != VERSION {
        return Err(RegionError::UnsupportedVersion);
    }
    let through = WalCursor {
        offset: reader.read_u64_le().map_err(|_| RegionError::Truncated)?,
    };
    let count = usize::from(reader.read_u16_le().map_err(|_| RegionError::Truncated)?);
    if count == 0 || count > REGION_SLOTS {
        return Err(RegionError::InvalidChunkCount(count));
    }
    let mut slots = BTreeSet::new();
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let slot = reader.read_u16_le().map_err(|_| RegionError::Truncated)?;
        if usize::from(slot) >= REGION_SLOTS {
            return Err(RegionError::InvalidSlot(slot));
        }
        if !slots.insert(slot) {
            return Err(RegionError::DuplicateSlot(slot));
        }
        let last_commit = reader.read_u64_le().map_err(|_| RegionError::Truncated)?;
        let length = usize::try_from(reader.read_u32_le().map_err(|_| RegionError::Truncated)?)
            .map_err(|_| RegionError::FrameTooLarge)?;
        if length > MAX_FRAME {
            return Err(RegionError::FrameTooLarge);
        }
        let chunk_bytes = reader
            .read_bytes(length)
            .map_err(|_| RegionError::Truncated)?;
        let chunk = decode_chunk(chunk_bytes, registry)?;
        let (actual_region, actual_slot) = split_region(chunk.pos);
        if actual_region != region {
            return Err(RegionError::WrongRegion {
                expected: region,
                actual: actual_region,
            });
        }
        if actual_slot != slot {
            return Err(RegionError::SlotMismatch {
                encoded: slot,
                actual: actual_slot,
            });
        }
        entries.push((slot, RegionEntry { chunk, last_commit }));
    }
    if !reader.is_empty() {
        return Err(RegionError::TrailingBytes);
    }
    Ok((through, entries))
}

/// Computes external sector fragmentation ratio in `[0.0, 1.0]` given `allocated_sectors`
/// and the `contiguous_span_sectors` between the lowest and highest allocated sector.
#[must_use]
pub fn region_sector_fragmentation_ratio(
    allocated_sectors: u32,
    contiguous_span_sectors: u32,
) -> f32 {
    if allocated_sectors == 0 || contiguous_span_sectors <= allocated_sectors {
        return 0.0;
    }
    let hole_sectors = contiguous_span_sectors - allocated_sectors;
    (hole_sectors as f32 / contiguous_span_sectors as f32).clamp(0.0, 1.0)
}

#[derive(Debug, thiserror::Error)]
#[error("region error: {self:?}")]
pub enum RegionError {
    Io(std::io::Error),
    Codec(CodecError),
    InvalidHeader,
    UnsupportedVersion,
    ChecksumMismatch,
    WrongRegion {
        expected: RegionPos,
        actual: RegionPos,
    },
    InvalidChunkCount(usize),
    InvalidSlot(u16),
    DuplicateSlot(u16),
    SlotMismatch {
        encoded: u16,
        actual: u16,
    },
    RevisionConflict(ChunkPos),
    CheckpointRollback,
    FrameTooLarge,
    FileTooLarge,
    Truncated,
    TrailingBytes,
}
impl From<std::io::Error> for RegionError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}
impl From<CodecError> for RegionError {
    fn from(error: CodecError) -> Self {
        Self::Codec(error)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn temp_path() -> std::path::PathBuf {
        static NEXT_PATH: AtomicU64 = AtomicU64::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT_PATH.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "voxy-region-{}-{nonce}-{sequence}.vxr",
            std::process::id()
        ))
    }

    #[test]
    fn euclidean_region_mapping_is_stable_across_negative_edges() {
        assert_eq!(
            split_region(ChunkPos { x: -1, y: -8, z: 8 }),
            (RegionPos { x: -1, y: -1, z: 1 }, 7)
        );
        assert_eq!(
            split_region(ChunkPos {
                x: -8,
                y: -9,
                z: -9
            }),
            (
                RegionPos {
                    x: -1,
                    y: -2,
                    z: -2
                },
                504
            )
        );
        assert_eq!(
            split_region(ChunkPos { x: 7, y: 7, z: 7 }),
            (RegionPos { x: 0, y: 0, z: 0 }, 511)
        );
    }

    #[test]
    fn checkpoint_round_trip_preserves_latest_chunk_and_cursor() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (region, _) = split_region(chunk.pos);
        let (mut store, initial) = RegionStore::open(&path, region, &registry).unwrap();
        assert_eq!(initial.valid_bytes, u64::try_from(HEADER_LEN).unwrap());
        let checkpoint = store
            .checkpoint(&[(chunk.clone(), 41)], WalCursor { offset: 900 }, &registry)
            .unwrap();
        assert_eq!(
            checkpoint.revisions.as_ref(),
            &[(chunk.pos, chunk.revision)]
        );
        store.sync_all().unwrap();
        drop(store);

        let (reopened, recovery) = RegionStore::open(&path, region, &registry).unwrap();
        assert_eq!(recovery.chunk_count, 1);
        assert_eq!(recovery.checkpoint_through, Some(WalCursor { offset: 900 }));
        assert!(!recovery.discarded_tail);
        assert_eq!(reopened.load(chunk.pos), Some(chunk));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn corrupt_checkpoint_preserves_the_following_frame() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (region, _) = split_region(chunk.pos);
        let (mut store, _) = RegionStore::open(&path, region, &registry).unwrap();
        store
            .checkpoint(&[(chunk, 2)], WalCursor { offset: 123 }, &registry)
            .unwrap();
        drop(store);
        let mut bytes = fs::read(&path).unwrap();
        bytes.extend_from_within(HEADER_LEN..);
        bytes[HEADER_LEN + 8] ^= 1;
        fs::write(&path, &bytes).unwrap();
        assert!(RegionStore::open(&path, region, &registry).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn incomplete_checkpoint_frame_is_discarded_atomically() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (region, _) = split_region(chunk.pos);
        let (mut store, _) = RegionStore::open(&path, region, &registry).unwrap();
        store
            .checkpoint(&[(chunk.clone(), 2)], WalCursor { offset: 123 }, &registry)
            .unwrap();
        let valid = store.cursor;
        drop(store);
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"RCP1\x20\x00").unwrap();
        file.sync_data().unwrap();
        drop(file);

        let (reopened, recovery) = RegionStore::open(&path, region, &registry).unwrap();
        assert!(recovery.discarded_tail);
        assert_eq!(recovery.valid_bytes, valid);
        assert_eq!(fs::metadata(&path).unwrap().len(), valid);
        assert_eq!(reopened.load(chunk.pos), Some(chunk));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn header_prevents_opening_file_as_the_wrong_region() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (region, _) = split_region(chunk.pos);
        let (store, _) = RegionStore::open(&path, region, &registry).unwrap();
        drop(store);
        let wrong = RegionPos {
            x: region.x + 1,
            ..region
        };
        assert!(matches!(
            RegionStore::open(&path, wrong, &registry),
            Err(RegionError::WrongRegion { .. })
        ));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn equal_revision_cannot_be_rebound_to_another_commit() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (region, _) = split_region(chunk.pos);
        let (mut store, _) = RegionStore::open(&path, region, &registry).unwrap();
        store
            .checkpoint(&[(chunk.clone(), 10)], WalCursor { offset: 100 }, &registry)
            .unwrap();
        assert!(matches!(
            store.checkpoint(
                &[(chunk.clone(), 11)],
                WalCursor { offset: 101 },
                &registry,
            ),
            Err(RegionError::RevisionConflict(pos)) if pos == chunk.pos
        ));
        drop(store);
        let (reopened, _) = RegionStore::open(&path, region, &registry).unwrap();
        assert_eq!(reopened.load(chunk.pos), Some(chunk));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn vacuum_compacts_superseded_checkpoint_frames_and_preserves_latest_chunks() {
        let path = temp_path();
        let (registry, mut chunk) = crate::codec::tests::sample_chunk();
        let (region, _) = split_region(chunk.pos);
        let (mut store, _) = RegionStore::open(&path, region, &registry).unwrap();
        for rev in 1..=4_u64 {
            chunk.revision = voxy_world::ChunkRevision::from_raw(rev);
            store
                .checkpoint(
                    &[(chunk.clone(), rev)],
                    WalCursor { offset: rev * 100 },
                    &registry,
                )
                .unwrap();
        }
        let (before, after) = store.vacuum(&registry).unwrap();
        assert!(after < before);
        assert!(store.fragmentation_ratio(&registry) < 1e-6);
        // Appending after vacuum must write to the newly replaced file cleanly!
        chunk.revision = voxy_world::ChunkRevision::from_raw(5);
        store
            .checkpoint(&[(chunk.clone(), 5)], WalCursor { offset: 500 }, &registry)
            .unwrap();
        drop(store);
        let (reopened, recovery) = RegionStore::open(&path, region, &registry).unwrap();
        assert!(!recovery.discarded_tail);
        assert_eq!(recovery.checkpoint_through, Some(WalCursor { offset: 500 }));
        assert_eq!(reopened.load(chunk.pos), Some(chunk));
        fs::remove_file(path).unwrap();

        assert!((region_sector_fragmentation_ratio(10, 10) - 0.0).abs() < 1e-6);
        assert!((region_sector_fragmentation_ratio(10, 40) - 0.75).abs() < 1e-6);
    }
}
