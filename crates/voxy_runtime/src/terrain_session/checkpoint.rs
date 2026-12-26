//! Versioned compact post-images in the same chunk codec as the world WAL.
//! Generated chunks, light and meshes are reproducible and never stored here.
use super::*;
use std::sync::Arc;
use voxy_storage::{StoredChunk, decode_chunk, encode_chunk};

const TAG: &[u8; 8] = b"VOXYTR01";
pub const MAX_CHECKPOINT_BYTES: usize = 16 * 1024 * 1024;
const BAD: TerrainError = TerrainError::InvalidCheckpoint;

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (front, rest) = self.0.split_at_checked(n).ok_or(BAD)?;
        self.0 = rest;
        Ok(front)
    }
    fn fixed<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| BAD)
    }
    fn len(&mut self) -> Result<usize> {
        usize::try_from(u32::from_le_bytes(self.fixed()?)).map_err(|_| BAD)
    }
}

impl TerrainSession {
    /// Portable save of the seed, view, commit watermark and all modified chunks.
    ///
    /// # Errors
    /// Returns codec errors or an over-budget payload without changing the session.
    pub fn checkpoint(&self) -> Result<Vec<u8>> {
        let mut out = Vec::from(TAG.as_slice());
        out.extend(self.seed.to_le_bytes());
        out.extend(self.radius.to_le_bytes());
        for v in self.center() {
            out.extend(v.to_le_bytes());
        }
        out.extend(self.commits.to_le_bytes());
        out.extend(
            u32::try_from(self.edits.len())
                .map_err(|_| TerrainError::Budget)?
                .to_le_bytes(),
        );
        for (&pos, snapshot) in &self.edits {
            let entry = StoredChunk {
                pos,
                revision: snapshot.revision,
                data: (*snapshot.data).clone(),
            };
            let bytes = encode_chunk(&entry, self.world.registry())?;
            if out.len() + bytes.len() + 4 + blake3::OUT_LEN > MAX_CHECKPOINT_BYTES {
                return Err(TerrainError::Budget);
            }
            out.extend(
                u32::try_from(bytes.len())
                    .map_err(|_| TerrainError::Budget)?
                    .to_le_bytes(),
            );
            out.extend(bytes);
        }
        let digest = blake3::hash(&out);
        out.extend(digest.as_bytes());
        Ok(out)
    }

    /// Rebuild a fully validated candidate. No data from an old session or its
    /// temporary archive is used. The caller swaps it in only on success.
    ///
    /// # Errors
    /// Rejects truncation, checksum or version mismatch, invalid block data,
    /// out-of-range metadata, duplicate or unsorted records and trailing bytes.
    pub fn restore(data: &[u8]) -> Result<Self> {
        if data.len() > MAX_CHECKPOINT_BYTES {
            return Err(TerrainError::Budget);
        }
        let (body, digest) = data.split_at(data.len().checked_sub(blake3::OUT_LEN).ok_or(BAD)?);
        if blake3::hash(body).as_bytes() != digest {
            return Err(BAD);
        }
        let mut r = Reader(body);
        if r.take(TAG.len())? != TAG {
            return Err(BAD);
        }
        let seed = u64::from_le_bytes(r.fixed()?);
        let radius = i32::from_le_bytes(r.fixed()?);
        let center = validate_window(
            [
                i64::from_le_bytes(r.fixed()?),
                i64::from_le_bytes(r.fixed()?),
            ],
            radius,
        )?;
        let commits = u64::from_le_bytes(r.fixed()?);
        let count = r.len()?;
        if count > MAX_EDITED_CHUNKS || (commits == 0) != (count == 0) || commits == u64::MAX {
            return Err(BAD);
        }
        // Load just the registry and minimal halo before allocating the target window.
        let mut session = Self::new(seed, 0)?;
        let mut world = session.world.clone();
        for _ in 0..count {
            let size = r.len()?;
            let chunk = decode_chunk(r.take(size)?, world.registry())?;
            let pos = chunk.pos;
            let bound = (MAX_CENTER + i64::from(MAX_BOOTSTRAP_RADIUS)) as u64;
            if pos.y != 0
                || pos.x.unsigned_abs() > bound
                || pos.z.unsigned_abs() > bound
                || session
                    .edits
                    .last_key_value()
                    .is_some_and(|(prev, _)| *prev >= pos)
                || matches!(chunk.revision.get(), 0 | u64::MAX)
            {
                return Err(BAD);
            }
            let snapshot = ChunkSnapshot {
                pos,
                revision: chunk.revision,
                data: Arc::new(chunk.data),
            };
            world.apply_persisted_chunk(snapshot.clone(), commits.checked_sub(1))?;
            session.edits.insert(pos, snapshot);
        }
        if !r.0.is_empty() {
            return Err(BAD);
        }
        session.commits = commits;
        session.radius = radius;
        session.chunks.clear();
        session.publish(world, center)?;
        Ok(session)
    }
}
