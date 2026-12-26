use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

use voxy_core::{ByteReader, ByteWriter};
use voxy_world::{BlockRegistry, CommitReceipt};

use crate::codec::checksum;
use crate::{CodecError, StoredChunk, decode_chunk, encode_chunk};

const MAGIC: &[u8; 4] = b"VWAL";
const VERSION: u16 = 1;
const MAX_FRAME: usize = 64 * 1024 * 1024;
const MAX_WAL: u64 = 1024 * 1024 * 1024;
const MAX_CHUNKS_PER_COMMIT: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersistCommit {
    pub sequence: u64,
    pub chunks: Vec<StoredChunk>,
}

impl From<&CommitReceipt> for PersistCommit {
    /// Captures the complete canonical post-image of every chunk touched by a world commit.
    fn from(receipt: &CommitReceipt) -> Self {
        Self {
            sequence: receipt.commit.get(),
            chunks: receipt
                .chunks
                .iter()
                .map(|delta| StoredChunk {
                    pos: delta.pos,
                    revision: delta.after_revision,
                    data: (*delta.after).clone(),
                })
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct WalCursor {
    pub offset: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WalRecovery {
    pub commits: Vec<PersistCommit>,
    pub valid_bytes: u64,
    pub discarded_tail: bool,
}

#[derive(Debug)]
pub struct WalWriter {
    file: File,
    next_sequence: u64,
    cursor: u64,
}

impl WalWriter {
    #[must_use]
    pub const fn next_sequence(&self) -> u64 {
        self.next_sequence
    }

    /// Opens the sole writer, recovers committed frames and truncates an incomplete final frame.
    ///
    /// # Errors
    ///
    /// Returns I/O, codec, size or sequence errors. The returned recovery explicitly reports any
    /// discarded tail so callers can surface degraded-save diagnostics.
    pub fn open(
        path: impl AsRef<Path>,
        registry: &BlockRegistry,
    ) -> Result<(Self, WalRecovery), WalError> {
        let path = path.as_ref();
        let recovery = recover_wal(path, registry)?;
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(path)?;
        if recovery.discarded_tail {
            file.set_len(recovery.valid_bytes)?;
            file.sync_all()?;
        }
        file.seek(SeekFrom::Start(recovery.valid_bytes))?;
        let next_sequence = recovery.commits.last().map_or(Ok(0), |commit| {
            commit
                .sequence
                .checked_add(1)
                .ok_or(WalError::SequenceOverflow)
        })?;
        Ok((
            Self {
                file,
                next_sequence,
                cursor: recovery.valid_bytes,
            },
            recovery,
        ))
    }

    /// Appends one complete transaction frame and executes a durability barrier before ack.
    ///
    /// # Errors
    ///
    /// Rejects non-gap-free sequences, empty/oversized commits and codec/I/O failures.
    pub fn append(
        &mut self,
        commit: &PersistCommit,
        registry: &BlockRegistry,
    ) -> Result<WalCursor, WalError> {
        if commit.sequence != self.next_sequence {
            return Err(WalError::UnexpectedSequence {
                expected: self.next_sequence,
                actual: commit.sequence,
            });
        }
        let frame = encode_commit(commit, registry)?;
        let next_cursor = checked_wal_end(self.cursor, frame.len())?;
        let next_sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or(WalError::SequenceOverflow)?;
        self.file.write_all(&frame)?;
        self.file.sync_data()?;
        self.cursor = next_cursor;
        self.next_sequence = next_sequence;
        Ok(WalCursor {
            offset: self.cursor,
        })
    }

    /// Appends a batch of consecutive transaction frames in a single write + durability barrier (`GroupCommit`).
    ///
    /// # Errors
    ///
    /// Rejects empty batches, non-gap-free sequences, oversized frames/WAL, and codec/I/O failures
    /// without mutating the file on validation errors.
    pub fn append_batch(
        &mut self,
        commits: &[PersistCommit],
        registry: &BlockRegistry,
    ) -> Result<WalCursor, WalError> {
        if commits.is_empty() {
            return Ok(WalCursor {
                offset: self.cursor,
            });
        }
        let mut expected_seq = self.next_sequence;
        let mut next_cursor = self.cursor;
        let mut combined = Vec::new();
        for commit in commits {
            if commit.sequence != expected_seq {
                return Err(WalError::UnexpectedSequence {
                    expected: expected_seq,
                    actual: commit.sequence,
                });
            }
            expected_seq = expected_seq
                .checked_add(1)
                .ok_or(WalError::SequenceOverflow)?;
            let frame = encode_commit(commit, registry)?;
            next_cursor = checked_wal_end(next_cursor, frame.len())?;
            combined.extend_from_slice(&frame);
        }
        self.file.write_all(&combined)?;
        self.file.sync_data()?;
        self.cursor = next_cursor;
        self.next_sequence = expected_seq;
        Ok(WalCursor {
            offset: self.cursor,
        })
    }

    /// Flushes file metadata as a stronger checkpoint/shutdown barrier.
    ///
    /// # Errors
    ///
    /// Returns the platform I/O failure.
    pub fn sync_all(&self) -> Result<(), WalError> {
        self.file.sync_all().map_err(WalError::Io)
    }
}

/// Scans complete checksum-valid transaction frames and reports the first invalid tail.
///
/// # Errors
///
/// Rejects I/O, oversized WAL/frames, invalid committed payloads and non-gap-free sequences.
pub fn recover_wal(
    path: impl AsRef<Path>,
    registry: &BlockRegistry,
) -> Result<WalRecovery, WalError> {
    let path = path.as_ref();
    if !path.exists() {
        return Ok(WalRecovery {
            commits: Vec::new(),
            valid_bytes: 0,
            discarded_tail: false,
        });
    }
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    if file_len > MAX_WAL {
        return Err(WalError::WalTooLarge);
    }
    let mut bytes =
        Vec::with_capacity(usize::try_from(file_len).map_err(|_| WalError::WalTooLarge)?);
    file.read_to_end(&mut bytes)?;
    let mut offset = 0_usize;
    let mut commits = Vec::new();
    while bytes.len().saturating_sub(offset) >= 12 {
        if bytes.get(offset..offset + 4) != Some(MAGIC.as_slice()) {
            return Err(CodecError::BadMagic.into());
        }
        let length = u32::from_le_bytes(
            bytes[offset + 4..offset + 8]
                .try_into()
                .map_err(|_| WalError::Truncated)?,
        );
        let length = usize::try_from(length).map_err(|_| WalError::FrameTooLarge)?;
        if length > MAX_FRAME {
            return Err(WalError::FrameTooLarge);
        }
        let frame_end = offset
            .checked_add(8)
            .and_then(|value| value.checked_add(length))
            .and_then(|value| value.checked_add(4))
            .ok_or(WalError::WalTooLarge)?;
        let Some(frame) = bytes.get(offset..frame_end) else {
            break;
        };
        let expected = u32::from_le_bytes(
            frame[frame.len() - 4..]
                .try_into()
                .map_err(|_| WalError::Truncated)?,
        );
        if checksum(&frame[..frame.len() - 4]) != expected {
            return Err(CodecError::ChecksumMismatch.into());
        }
        let commit = decode_commit(&frame[8..8 + length], registry)?;
        let expected_sequence = commits.last().map_or(0, |previous: &PersistCommit| {
            previous.sequence.saturating_add(1)
        });
        if commit.sequence != expected_sequence {
            return Err(WalError::UnexpectedSequence {
                expected: expected_sequence,
                actual: commit.sequence,
            });
        }
        commits.push(commit);
        offset = frame_end;
    }
    crate::codec::validate_partial_tail(&bytes[offset..], MAGIC)?;
    Ok(WalRecovery {
        commits,
        valid_bytes: u64::try_from(offset).map_err(|_| WalError::WalTooLarge)?,
        discarded_tail: offset != bytes.len(),
    })
}

fn checked_wal_end(cursor: u64, length: usize) -> Result<u64, WalError> {
    let length = u64::try_from(length).map_err(|_| WalError::WalTooLarge)?;
    cursor
        .checked_add(length)
        .filter(|&end| end <= MAX_WAL)
        .ok_or(WalError::WalTooLarge)
}

fn encode_commit(commit: &PersistCommit, registry: &BlockRegistry) -> Result<Vec<u8>, WalError> {
    if commit.chunks.is_empty() || commit.chunks.len() > MAX_CHUNKS_PER_COMMIT {
        return Err(WalError::InvalidChunkCount(commit.chunks.len()));
    }
    let mut payload_buf = Vec::new();
    let mut payload = ByteWriter::new(&mut payload_buf);
    payload.write_u16_le(VERSION);
    payload.write_u64_le(commit.sequence);
    payload.write_u16_le(
        u16::try_from(commit.chunks.len())
            .map_err(|_| WalError::InvalidChunkCount(commit.chunks.len()))?,
    );
    for chunk in &commit.chunks {
        let bytes = encode_chunk(chunk, registry)?;
        payload.write_u32_le(u32::try_from(bytes.len()).map_err(|_| WalError::FrameTooLarge)?);
        payload.write_bytes(&bytes);
    }
    if payload.len() > MAX_FRAME {
        return Err(WalError::FrameTooLarge);
    }
    let mut frame_buf = Vec::with_capacity(payload.len() + 12);
    let mut frame = ByteWriter::new(&mut frame_buf);
    frame.write_bytes(MAGIC);
    frame.write_u32_le(u32::try_from(payload.len()).map_err(|_| WalError::FrameTooLarge)?);
    frame.write_bytes(payload.as_slice());
    let crc = checksum(frame.as_slice());
    frame.write_u32_le(crc);
    Ok(frame_buf)
}

fn decode_commit(bytes: &[u8], registry: &BlockRegistry) -> Result<PersistCommit, WalError> {
    let mut reader = ByteReader::new(bytes);
    if reader.read_u16_le().map_err(|_| WalError::Truncated)? != VERSION {
        return Err(WalError::UnsupportedVersion);
    }
    let sequence = reader.read_u64_le().map_err(|_| WalError::Truncated)?;
    let count = usize::from(reader.read_u16_le().map_err(|_| WalError::Truncated)?);
    if count == 0 || count > MAX_CHUNKS_PER_COMMIT {
        return Err(WalError::InvalidChunkCount(count));
    }
    let mut chunks = Vec::with_capacity(count);
    for _ in 0..count {
        let length = usize::try_from(reader.read_u32_le().map_err(|_| WalError::Truncated)?)
            .map_err(|_| WalError::FrameTooLarge)?;
        if length > MAX_FRAME {
            return Err(WalError::FrameTooLarge);
        }
        let chunk_bytes = reader.read_bytes(length).map_err(|_| WalError::Truncated)?;
        chunks.push(decode_chunk(chunk_bytes, registry)?);
    }
    if !reader.is_empty() {
        return Err(WalError::TrailingBytes);
    }
    Ok(PersistCommit { sequence, chunks })
}

/// Computes a normalized WAL checkpoint urgency score in `[0.0, 1.0]` combining log size
/// pressure (`wal_bytes / max_wal_bytes`), dirty-page count pressure, and time elapsed since the
/// last region checkpoint.
#[must_use]
pub fn wal_checkpoint_urgency_score(
    wal_bytes: u64,
    max_wal_bytes: u64,
    dirty_pages: usize,
    elapsed_since_sync_s: f32,
) -> f32 {
    let size_ratio = if max_wal_bytes > 0 {
        (wal_bytes as f64 / max_wal_bytes as f64).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    let page_ratio = (dirty_pages as f32 / 256.0).clamp(0.0, 1.0);
    let time_ratio = if elapsed_since_sync_s.is_finite() && elapsed_since_sync_s > 0.0 {
        (elapsed_since_sync_s / 60.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if size_ratio >= 0.95 {
        return 1.0;
    }
    (0.55 * size_ratio + 0.30 * page_ratio + 0.15 * time_ratio)
        .max(size_ratio)
        .clamp(0.0, 1.0)
}

#[derive(Debug, thiserror::Error)]
#[error("WAL error: {self:?}")]
pub enum WalError {
    Io(std::io::Error),
    Codec(CodecError),
    UnsupportedVersion,
    InvalidChunkCount(usize),
    UnexpectedSequence { expected: u64, actual: u64 },
    SequenceOverflow,
    FrameTooLarge,
    WalTooLarge,
    Truncated,
    TrailingBytes,
}

impl From<std::io::Error> for WalError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<CodecError> for WalError {
    fn from(error: CodecError) -> Self {
        Self::Codec(error)
    }
}

/// Compact XOR + zero-run-length encoded delta patch between two equal-length serialized
/// chunk payloads (`XorDeltaChunkPatch`) for bandwidth-efficient WAL journaling.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct XorDeltaChunkPatch {
    pub len: usize,
    pub runs: Vec<(u32, Vec<u8>)>,
}

impl XorDeltaChunkPatch {
    /// Computes the sparse non-zero XOR diff spans (`(offset, xor_bytes)`) between `prev` and `curr`.
    #[must_use]
    pub fn encode(prev: &[u8], curr: &[u8]) -> Option<Self> {
        if prev.len() != curr.len() || prev.len() > u32::MAX as usize {
            return None;
        }
        let mut runs = Vec::new();
        let mut i = 0usize;
        while i < prev.len() {
            if prev[i] == curr[i] {
                i += 1;
                continue;
            }
            let start = i;
            let mut diff = Vec::new();
            while i < prev.len() && prev[i] != curr[i] {
                diff.push(prev[i] ^ curr[i]);
                i += 1;
            }
            runs.push((start as u32, diff));
        }
        Some(Self {
            len: prev.len(),
            runs,
        })
    }

    /// Reconstructs `curr` by applying the XOR delta runs onto `prev`.
    #[must_use]
    pub fn apply(&self, prev: &[u8]) -> Option<Vec<u8>> {
        if prev.len() != self.len {
            return None;
        }
        let mut out = prev.to_vec();
        for (offset, diff) in &self.runs {
            let start = *offset as usize;
            let end = start.checked_add(diff.len())?;
            let slice = out.get_mut(start..end)?;
            for (dst, &xor_byte) in slice.iter_mut().zip(diff) {
                *dst ^= xor_byte;
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use voxy_core::{VoxelPos, WorldEpoch};
    use voxy_world::{
        BlockStateId, EditSource, EditTxn, GeneratedChunk, VoxelWrite, World, WorldLimits,
    };

    fn temp_path() -> std::path::PathBuf {
        static NEXT_PATH: AtomicU64 = AtomicU64::new(0);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT_PATH.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "voxy-wal-{}-{nonce}-{sequence}.bin",
            std::process::id()
        ))
    }

    #[test]
    fn durable_append_recovers_gap_free_commits() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (mut writer, initial) = WalWriter::open(&path, &registry).unwrap();
        assert!(initial.commits.is_empty());
        let first = PersistCommit {
            sequence: 0,
            chunks: vec![chunk.clone()],
        };
        let first_cursor = writer.append(&first, &registry).unwrap();
        let second = PersistCommit {
            sequence: 1,
            chunks: vec![chunk],
        };
        let second_cursor = writer.append(&second, &registry).unwrap();
        assert!(second_cursor.offset > first_cursor.offset);
        drop(writer);
        let recovered = recover_wal(&path, &registry).unwrap();
        assert_eq!(recovered.commits, vec![first, second]);
        assert!(!recovered.discarded_tail);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn damaged_frame_never_discards_later_commits() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (mut writer, _) = WalWriter::open(&path, &registry).unwrap();
        for sequence in 0..3 {
            writer
                .append(
                    &PersistCommit {
                        sequence,
                        chunks: vec![chunk.clone()],
                    },
                    &registry,
                )
                .unwrap();
        }
        drop(writer);
        let bytes = fs::read(&path).unwrap();
        let size = bytes.len() / 3;
        for start in [0, size, 2 * size] {
            for index in [start, start + 9, start + size - 1] {
                let mut damaged = bytes.clone();
                damaged[index] ^= 1;
                fs::write(&path, &damaged).unwrap();
                assert!(WalWriter::open(&path, &registry).is_err());
                assert_eq!(fs::read(&path).unwrap(), damaged);
            }
        }
        let mut bad_length = bytes;
        bad_length[size + 4..size + 8].copy_from_slice(&40960_u32.to_le_bytes());
        fs::write(&path, &bad_length).unwrap();
        assert!(WalWriter::open(&path, &registry).is_err());
        assert_eq!(fs::read(&path).unwrap(), bad_length);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn wal_limit_checked_before_any_write() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (mut writer, _) = WalWriter::open(&path, &registry).unwrap();
        let commit = PersistCommit {
            sequence: 0,
            chunks: vec![chunk],
        };
        let size = u64::try_from(encode_commit(&commit, &registry).unwrap().len()).unwrap();
        writer.cursor = MAX_WAL - size + 1;
        assert!(matches!(
            writer.append(&commit, &registry),
            Err(WalError::WalTooLarge)
        ));
        assert!(matches!(
            writer.append_batch(std::slice::from_ref(&commit), &registry),
            Err(WalError::WalTooLarge)
        ));
        assert_eq!(writer.next_sequence(), 0);
        assert_eq!(fs::metadata(&path).unwrap().len(), 0);
        writer.cursor = MAX_WAL - size;
        assert_eq!(writer.append(&commit, &registry).unwrap().offset, MAX_WAL);
        drop(writer);
        assert_eq!(recover_wal(&path, &registry).unwrap().commits, vec![commit]);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn incomplete_tail_is_reported_and_truncated_on_open() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (mut writer, _) = WalWriter::open(&path, &registry).unwrap();
        writer
            .append(
                &PersistCommit {
                    sequence: 0,
                    chunks: vec![chunk],
                },
                &registry,
            )
            .unwrap();
        let valid = writer.cursor;
        drop(writer);
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"VWAL\x20\x00").unwrap();
        file.sync_data().unwrap();
        drop(file);
        let recovery = recover_wal(&path, &registry).unwrap();
        assert!(recovery.discarded_tail);
        assert_eq!(recovery.valid_bytes, valid);
        let (_writer, reopened) = WalWriter::open(&path, &registry).unwrap();
        assert!(reopened.discarded_tail);
        assert_eq!(fs::metadata(&path).unwrap().len(), valid);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn writer_rejects_sequence_gaps_before_io() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (mut writer, _) = WalWriter::open(&path, &registry).unwrap();
        assert!(matches!(
            writer.append(
                &PersistCommit {
                    sequence: 2,
                    chunks: vec![chunk],
                },
                &registry,
            ),
            Err(WalError::UnexpectedSequence {
                expected: 0,
                actual: 2
            })
        ));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn world_receipt_becomes_a_complete_persistable_post_image() {
        let (registry, initial) = crate::codec::tests::sample_chunk();
        let registry = Arc::new(registry);
        let mut world = World::new(
            WorldEpoch::new(9).unwrap(),
            Arc::clone(&registry),
            WorldLimits::default(),
        );
        world
            .insert_generated(GeneratedChunk {
                pos: initial.pos,
                data: initial.data,
            })
            .unwrap();
        let receipt = world
            .commit(EditTxn {
                source: EditSource::Player(7),
                expected: Vec::new(),
                writes: vec![VoxelWrite {
                    pos: VoxelPos {
                        x: initial.pos.x * 32,
                        y: initial.pos.y * 32,
                        z: initial.pos.z * 32,
                    },
                    block: BlockStateId::AIR,
                }],
            })
            .unwrap();

        let persisted = PersistCommit::from(&receipt);
        assert_eq!(persisted.sequence, receipt.commit.get());
        assert_eq!(persisted.chunks.len(), 1);
        assert_eq!(persisted.chunks[0].pos, initial.pos);
        assert_eq!(
            persisted.chunks[0].revision,
            receipt.chunks[0].after_revision
        );
        assert_eq!(persisted.chunks[0].data, *receipt.chunks[0].after);
        let encoded = encode_chunk(&persisted.chunks[0], &registry).unwrap();
        assert_eq!(
            decode_chunk(&encoded, &registry).unwrap(),
            persisted.chunks[0]
        );
    }

    #[test]
    fn append_batch_commits_multiple_frames_atomically() {
        let path = temp_path();
        let (registry, chunk) = crate::codec::tests::sample_chunk();
        let (mut writer, _) = WalWriter::open(&path, &registry).unwrap();
        let commits = vec![
            PersistCommit {
                sequence: 0,
                chunks: vec![chunk.clone()],
            },
            PersistCommit {
                sequence: 1,
                chunks: vec![chunk],
            },
        ];
        let cursor = writer.append_batch(&commits, &registry).unwrap();
        assert!(cursor.offset > 0);
        assert_eq!(writer.next_sequence(), 2);
        drop(writer);
        let recovered = recover_wal(&path, &registry).unwrap();
        assert_eq!(recovered.commits, commits);
        assert!(!recovered.discarded_tail);
        fs::remove_file(path).unwrap();

        let prev = vec![10_u8, 20, 30, 40, 50, 60];
        let curr = vec![10_u8, 25, 31, 40, 50, 99];
        let patch = XorDeltaChunkPatch::encode(&prev, &curr).unwrap();
        assert_eq!(patch.runs.len(), 2);
        assert_eq!(patch.apply(&prev).unwrap(), curr);

        assert!((wal_checkpoint_urgency_score(0, 1024, 0, 0.0) - 0.0).abs() < 1e-6);
        assert!(wal_checkpoint_urgency_score(900, 1000, 128, 30.0) > 0.85);
    }
}
