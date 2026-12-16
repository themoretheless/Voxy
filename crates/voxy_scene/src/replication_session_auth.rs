//! Keyed authentication and replay protection for authored replication sessions.
//!
//! The transport still owns encryption and identity provisioning; this module
//! authenticates every keyed server reply family and rejects replayed server
//! replies on the same client session.
//!
//! Every authenticated record starts with the 4-byte `VXSR` magic and one
//! family byte, followed by fixed big-endian prefix fields, a big-endian `u64`
//! nonce, a 32-byte keyed-BLAKE3 tag, a big-endian `u32` payload length and the
//! payload:
//!
//! | kind | header | prefix fields (BE) | payload |
//! | --- | --- | --- | --- |
//! | Snapshot | `VXSR\x01` | none | canonical `SnapshotUpdate` wire payload |
//! | Prediction | `VXSR\x02` | applied sequence, applied tick, state tick | canonical `SnapshotUpdate` wire payload |
//! | Character | `VXSR\x03` | applied sequence, applied tick | canonical character body |
//! | Checkpoint | `VXSR\x04` | tick, applied sequence, applied tick | exact slot bytes |
//! | Input ack | `VXSR\x05` | accepted sequence | empty |
//! | Applied input | `VXSR\x06` | sequence, applied tick | empty |
//! | Unsequenced input ack | `VXSR\x07` | none | empty |
//! | Scoped character | `VXSR\x0a` | session, epoch, applied sequence, applied tick | canonical character body |
//! | Scoped checkpoint | `VXSR\x0b` | session, epoch, tick, applied sequence, applied tick | exact slot bytes |
//! | Scoped input ack | `VXSR\x0c` | session, epoch, accepted sequence | empty |
//! | Scoped applied input | `VXSR\x0d` | session, epoch, sequence, applied tick | empty |
//! | Scoped unsequenced input ack | `VXSR\x0e` | session, epoch | empty |
//!
//! Tags cover the per-family domain, the nonce, the exact prefix bytes and the
//! exact payload bytes. Authenticated reads reject non-canonical payloads for
//! the JSON-based families and reject non-empty payloads for acknowledgements.
//! Legacy reply headers never begin with `VXSR`, so legacy and keyed frames
//! cannot be confused. Scoped families authenticate a client session id and a
//! server epoch in addition to the family fields; see
//! [`crate::ScopedCommandRequest`] and [`crate::ScopedRecord`] helpers.
//!
//! Client commands may durably persist the highest accepted nonce in a bounded
//! keyed `auth.watermark` file; see [`PersistentWatermark`].
//! Each durable watermark and server-nonce file is paired with a sibling
//! `.anchor` companion carrying a generation and keyed tag over the exact
//! primary bytes (see [`crate::PersistentClientEpoch`] for client epochs and
//! [`crate::state_anchor_path`]). Primary-only rollback, companion/primary
//! deletion, tamper and torn writes fail closed; unlocked loads bounded-retry
//! transient torn-pair gaps during concurrent updates. **Full-pair rollback**
//! (restoring both files to an older authentic consistent pair) and removing
//! every trusted state file are inherent limits without an external monotonic
//! anchor and are not detected; regression tests document both.
//!
//! Durable watermark and server-nonce high-water updates are serialized with a
//! sibling `.lock` file. A lock contains the `VXLK\x01` magic, a unique 16-byte
//! owner token, the owner PID and its creation time in Unix nanoseconds. Holders
//! keep the lock only for a brief atomic file update. A lock whose mtime is at
//! least 30 seconds old is treated as abandoned by a crashed process and is
//! reclaimed by atomically renaming it to a unique `.stale.*` sibling and
//! removing it; reclaimers serialize on a transient sibling `.reclaim.lock`
//! guard (same token format) so the re-check and rename cannot steal a freshly
//! created lock. Fresh, empty, corrupt or foreign locks are waited on and are
//! never silently replaced while fresh. Lock release removes the file only when
//! the on-disk token still matches the releasing owner.
use crate::replication::{
    SiblingLock, SiblingLockError, create_sibling_lock, is_stale_sibling_lock,
    observe_sibling_lock, sibling_lock_path, try_reclaim_stale_sibling_lock,
};
use crate::replication_hardening::{
    AnchorError, AnchorErrorKind, SERVER_NONCE_ANCHOR_DOMAIN, WATERMARK_ANCHOR_DOMAIN,
    load_watermark_with_retry, read_nonce_block_with_retry, validate_pair, write_anchored_primary,
};
use crate::{
    AuthenticatedRecordKind, DocumentError, PredictionUpdate, ReplicationClient, ReplicationServer,
    SCOPED_RECORD_SCOPE_BYTES, SceneDeltaStreamError, SnapshotBaseline, SnapshotUpdate,
    TickSnapshot,
};
use std::borrow::Cow;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::time::{Duration, SystemTime};

const TAG_BYTES: usize = 32;
const NONCE_BYTES: usize = 8;
const FRAME_LENGTH_BYTES: usize = 4;
const MAX_KEY_FILE_BYTES: usize = 66;
const PREDICTION_PREFIX_BYTES: usize = 3 * 8;
const KEY_FILE_FORMAT: &str =
    "expected 64 hexadecimal digits with optional line ending or 32 raw bytes";
const SIBLING_LOCK_ATTEMPTS: usize = 100;
const SIBLING_LOCK_POLL: Duration = Duration::from_millis(5);
/// A sibling lock is reclaimable only when its file mtime is at least this old.
/// Critical sections are brief atomic file updates, so a live holder should
/// never keep a lock for this long.
pub(crate) const SIBLING_LOCK_STALE_AGE: Duration = Duration::from_secs(30);
/// Bound on consecutive stale-lock reclaim attempts in one acquisition so a
/// pathological lock-churn loop still terminates with `Busy`/`Locked`.
pub(crate) const SIBLING_LOCK_RECLAIM_ATTEMPTS: usize = 8;
pub(crate) const SIBLING_LOCK_MAGIC: [u8; 5] = *b"VXLK\x01";
pub(crate) const SIBLING_LOCK_TOKEN_BYTES: usize = 16;
pub(crate) const SIBLING_LOCK_FILE_BYTES: usize = 5 + SIBLING_LOCK_TOKEN_BYTES + 4 + 8;
pub(crate) static SIBLING_LOCK_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Keyed-BLAKE3 tag domain for snapshot records.
pub const SNAPSHOT_TAG_DOMAIN: &[u8] = b"voxy.replication.snapshot.v2";
/// Keyed-BLAKE3 tag domain for prediction records.
pub const PREDICTION_TAG_DOMAIN: &[u8] = b"voxy.replication.prediction.v2";
/// Keyed-BLAKE3 tag domain for epoch/session scoped snapshot records.
pub const SCOPED_SNAPSHOT_TAG_DOMAIN: &[u8] = b"voxy.replication.snapshot-epoch.v3";
/// Keyed-BLAKE3 tag domain for epoch/session scoped prediction records.
pub const SCOPED_PREDICTION_TAG_DOMAIN: &[u8] = b"voxy.replication.prediction-epoch.v3";
/// Keyed-BLAKE3 tag domain for character snapshot records.
pub const CHARACTER_TAG_DOMAIN: &[u8] = b"voxy.replication.character.v1";
/// Keyed-BLAKE3 tag domain for checkpoint records.
pub const CHECKPOINT_TAG_DOMAIN: &[u8] = b"voxy.replication.checkpoint.v1";
/// Keyed-BLAKE3 tag domain for sequenced input acknowledgement records.
pub const INPUT_ACK_TAG_DOMAIN: &[u8] = b"voxy.replication.input-ack.v1";
/// Keyed-BLAKE3 tag domain for applied-input records.
pub const APPLIED_INPUT_TAG_DOMAIN: &[u8] = b"voxy.replication.applied-input.v1";
/// Keyed-BLAKE3 tag domain for unsequenced input acknowledgement records.
pub const UNSEQUENCED_INPUT_ACK_TAG_DOMAIN: &[u8] = b"voxy.replication.unsequenced-input-ack.v1";
/// Keyed-BLAKE3 domain for durable client replay-watermark files.
pub const WATERMARK_TAG_DOMAIN: &[u8] = b"voxy.replication.client-watermark.v1";
/// Magic and format version of a durable replay-watermark file.
pub const WATERMARK_MAGIC: [u8; 5] = *b"VXSW\x01";
/// Exact size of a durable replay-watermark file: magic (5), nonce (8 BE),
/// keyed tag (32).
pub const WATERMARK_BYTES: usize = 45;
const MAX_WATERMARK_BYTES: usize = WATERMARK_BYTES + 1;
/// Keyed-BLAKE3 domain for durable server nonce high-water files.
pub const SERVER_NONCE_TAG_DOMAIN: &[u8] = b"voxy.replication.server-nonce.v1";
/// Magic and format version of a durable server nonce high-water file.
pub const SERVER_NONCE_MAGIC: [u8; 5] = *b"VXSN\x01";
/// Exact size of a durable server nonce file: magic (5), reserved block base
/// (8 BE), reserved block end (8 BE), keyed tag (32).
pub const SERVER_NONCE_BYTES: usize = 53;
/// Default number of nonces reserved per persisted server high-water update
/// (2^20).
pub const SERVER_NONCE_BLOCK: u64 = 1 << 20;
const MAX_SERVER_NONCE_BYTES: usize = SERVER_NONCE_BYTES + 1;

/// Magic prefix shared by every authenticated record header.
pub const AUTHENTICATED_MAGIC: [u8; 4] = *b"VXSR";
/// Snapshot record header (`VXSR\x01`); kept under the original public name.
pub const AUTHENTICATED_HEADER: [u8; 5] = *b"VXSR\x01";
/// Prediction record header (`VXSR\x02`).
pub const AUTHENTICATED_PREDICTION_HEADER: [u8; 5] = *b"VXSR\x02";
/// Character snapshot record header (`VXSR\x03`).
pub const AUTHENTICATED_CHARACTER_HEADER: [u8; 5] = *b"VXSR\x03";
/// Checkpoint record header (`VXSR\x04`).
pub const AUTHENTICATED_CHECKPOINT_HEADER: [u8; 5] = *b"VXSR\x04";
/// Sequenced input acknowledgement record header (`VXSR\x05`).
pub const AUTHENTICATED_INPUT_ACK_HEADER: [u8; 5] = *b"VXSR\x05";
/// Applied-input record header (`VXSR\x06`).
pub const AUTHENTICATED_APPLIED_INPUT_HEADER: [u8; 5] = *b"VXSR\x06";
/// Unsequenced input acknowledgement record header (`VXSR\x07`).
pub const AUTHENTICATED_UNSEQUENCED_INPUT_ACK_HEADER: [u8; 5] = *b"VXSR\x07";
/// Nonce field size in authenticated records.
pub const AUTHENTICATED_NONCE_BYTES: usize = NONCE_BYTES;
/// Tag field size in authenticated records.
pub const AUTHENTICATED_TAG_BYTES: usize = TAG_BYTES;
/// Snapshot record overhead: header, nonce, tag and payload length.
pub const AUTHENTICATED_OVERHEAD: usize = authenticated_record_overhead(0);

/// Fixed byte overhead of an authenticated record with `prefix_len` prefix
/// bytes: header (5), prefix, nonce (8), tag (32) and payload length (4). The
/// payload follows this overhead.
#[must_use]
pub const fn authenticated_record_overhead(prefix_len: usize) -> usize {
    AUTHENTICATED_HEADER.len() + prefix_len + NONCE_BYTES + TAG_BYTES + FRAME_LENGTH_BYTES
}

/// One parsed authenticated record. [`read_authenticated_record`] has already
/// matched the wire header to the expected [`AuthenticatedRecordKind`].
#[derive(Debug)]
pub struct AuthenticatedRecord {
    pub nonce: u64,
    pub prefix: Vec<u8>,
    pub tag: [u8; TAG_BYTES],
    pub payload: Vec<u8>,
}

/// Strictly increasing server-nonce watermark for authenticated reply families
/// accepted outside [`ReplicationClient`].
#[derive(Debug, Default)]
pub struct NonceWatermark {
    last: Option<u64>,
}

impl NonceWatermark {
    #[must_use]
    pub const fn new() -> Self {
        Self { last: None }
    }

    /// Restores a watermark from a previously persisted server nonce.
    #[must_use]
    pub const fn from_last(last: Option<u64>) -> Self {
        Self { last }
    }

    /// Highest nonce accepted so far.
    #[must_use]
    pub const fn last(&self) -> Option<u64> {
        self.last
    }

    /// Clears the watermark, e.g. for a new server session.
    pub fn reset(&mut self) {
        self.last = None;
    }

    /// Records a strictly increasing server nonce.
    /// # Errors
    /// Rejects repeated or older nonces.
    pub fn accept(&mut self, nonce: u64) -> Result<(), DocumentError> {
        if self.last.is_some_and(|last| nonce <= last) {
            return Err(DocumentError::Invalid("replication replay detected".into()));
        }
        self.last = Some(nonce);
        Ok(())
    }

    /// Verifies `record` under `kind` and `key`, then advances the watermark.
    /// # Errors
    /// Rejects bad tags/domains and repeated or older nonces.
    pub fn accept_record(
        &mut self,
        key: &ReplicationKey,
        kind: AuthenticatedRecordKind,
        record: &AuthenticatedRecord,
    ) -> Result<(), DocumentError> {
        if !key.verify_record(kind, record) {
            return Err(DocumentError::Invalid(
                "replication authentication failed".into(),
            ));
        }
        self.accept(record.nonce)
    }
}

/// Failure loading, validating or persisting a durable replay watermark.
#[derive(Debug, thiserror::Error)]
pub enum WatermarkFileError {
    #[error("replay watermark file {path} could not be read: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid replay watermark file {path}: {reason}")]
    Invalid { path: PathBuf, reason: &'static str },
    #[error("replay watermark file {path} rejected nonce {nonce} (stored watermark {stored:?})")]
    Replay {
        path: PathBuf,
        nonce: u64,
        stored: Option<u64>,
    },
    #[error("replay watermark file {path} could not be written: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("replay watermark lock {path} stayed busy")]
    Locked { path: PathBuf },
}

impl From<AnchorError> for WatermarkFileError {
    fn from(error: AnchorError) -> Self {
        let AnchorError { path, kind } = error;
        match kind {
            AnchorErrorKind::Invalid(reason) => Self::Invalid { path, reason },
            AnchorErrorKind::Read(source) => Self::Read { path, source },
            AnchorErrorKind::Write(source) => Self::Write { path, source },
        }
    }
}

/// Durable client-side replay watermark bound to one [`ReplicationKey`].
///
/// File format (45 bytes, `VXSW\x01`):
/// `magic[5] | nonce u64 BE | keyed BLAKE3 tag[32]`, where the tag covers
/// [`WATERMARK_TAG_DOMAIN`], the magic bytes and the nonce bytes. A missing
/// file starts unwatermarked; a file with another length, magic or tag
/// (including a modified nonce or a different key) is rejected. A sibling
/// `.anchor` companion (generation + keyed tag over the primary bytes) makes
/// primary-only rollback, companion/primary deletion, tamper and torn writes
/// fail closed; unlocked loads bounded-retry transient torn-pair gaps. Full-pair
/// rollback (restoring both files to an older consistent pair) and removing the
/// whole trusted pair remain inherent limits without an external monotonic
/// anchor: an older accepted nonce can then be replayed.
///
/// Updates are written to a unique sibling temporary file, synced and
/// atomically renamed while holding a sibling `.lock` file; the current file
/// is re-read under the lock so concurrent invocations keep the highest nonce.
/// The lock file carries a unique owner token (see module docs); an abandoned
/// lock is reclaimed only when its mtime is at least 30 seconds old, while
/// fresh, corrupt or foreign locks are waited on and reported as `Locked` after
/// a bounded retry window. Release removes the lock only if the on-disk token
/// still matches the owner.
#[derive(Debug)]
pub struct PersistentWatermark {
    path: PathBuf,
    key: ReplicationKey,
    last: Option<u64>,
}

impl PersistentWatermark {
    /// Loads an anchored watermark file; a missing pair starts unwatermarked.
    /// Retries transient torn-pair observations from concurrent updates.
    /// # Errors
    /// Rejects unreadable, malformed, truncated, oversized, tampered,
    /// primary-only-rolled-back, unanchored or wrong-key files; an older
    /// consistent full pair is accepted (documented full-pair rollback limit).
    pub fn load(
        path: impl Into<PathBuf>,
        key: &ReplicationKey,
    ) -> Result<Self, WatermarkFileError> {
        let path = path.into();
        let last = load_watermark_with_retry(&path, key)?;
        Ok(Self {
            path,
            key: key.clone(),
            last,
        })
    }

    /// Highest nonce loaded or accepted by this handle.
    #[must_use]
    pub const fn last(&self) -> Option<u64> {
        self.last
    }

    /// Path of the durable watermark file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Rejects a nonce that is not strictly greater than the loaded watermark
    /// without touching the file.
    /// # Errors
    /// Returns [`WatermarkFileError::Replay`] for repeated or older nonces.
    pub fn check(&self, nonce: u64) -> Result<(), WatermarkFileError> {
        if self.last.is_some_and(|last| nonce <= last) {
            return Err(WatermarkFileError::Replay {
                path: self.path.clone(),
                nonce,
                stored: self.last,
            });
        }
        Ok(())
    }

    /// Atomically persists and records a strictly higher nonce. The current
    /// file is re-read under an inter-process lock first; a lower or equal
    /// nonce is rejected so concurrent invocations keep the maximum. On any
    /// failure the in-memory watermark and existing file are left unchanged.
    /// # Errors
    /// Rejects replay, corrupt/unreadable current state, lock timeouts and
    /// write/rename failures.
    pub fn accept(&mut self, nonce: u64) -> Result<(), WatermarkFileError> {
        let _lock = self.lock()?;
        let on_disk = read_watermark_file(&self.path, &self.key)?;
        let stored = match (self.last, on_disk) {
            (Some(left), Some(right)) => Some(left.max(right)),
            (Some(value), None) | (None, Some(value)) => Some(value),
            (None, None) => None,
        };
        if stored.is_some_and(|last| nonce <= last) {
            return Err(WatermarkFileError::Replay {
                path: self.path.clone(),
                nonce,
                stored,
            });
        }
        write_watermark_file(&self.path, &self.key, nonce)?;
        self.last = Some(nonce);
        Ok(())
    }

    fn lock(&self) -> Result<SiblingLock, WatermarkFileError> {
        acquire_sibling_lock(&self.path, "auth.watermark").map_err(|error| match error {
            SiblingLockError::Busy(path) => WatermarkFileError::Locked { path },
            SiblingLockError::Io(source) => WatermarkFileError::Write {
                path: self.path.clone(),
                source,
            },
        })
    }
}

pub(crate) fn acquire_sibling_lock(
    target: &Path,
    default_name: &str,
) -> Result<SiblingLock, SiblingLockError> {
    let path = sibling_lock_path(target, default_name);
    let mut busy_attempts = 0_usize;
    let mut reclaim_attempts = 0_usize;
    while busy_attempts < SIBLING_LOCK_ATTEMPTS {
        match create_sibling_lock(&path) {
            Ok(lock) => return Ok(lock),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let now = SystemTime::now();
                let observation = match observe_sibling_lock(&path) {
                    Ok(Some(observation)) => Some(observation),
                    Ok(None) => None,
                    Err(source) => return Err(SiblingLockError::Io(source)),
                };
                if let Some(observation) = observation
                    && is_stale_sibling_lock(&observation, now)
                    && reclaim_attempts < SIBLING_LOCK_RECLAIM_ATTEMPTS
                {
                    match try_reclaim_stale_sibling_lock(&path, &observation) {
                        Ok(true) => {
                            reclaim_attempts += 1;
                            continue;
                        }
                        Ok(false) => {}
                        Err(source) => return Err(SiblingLockError::Io(source)),
                    }
                }
                busy_attempts += 1;
                if busy_attempts >= SIBLING_LOCK_ATTEMPTS {
                    break;
                }
                std::thread::sleep(SIBLING_LOCK_POLL);
            }
            Err(source) => return Err(SiblingLockError::Io(source)),
        }
    }
    Err(SiblingLockError::Busy(path))
}

pub(crate) fn read_watermark_file(
    path: &Path,
    key: &ReplicationKey,
) -> Result<Option<u64>, WatermarkFileError> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            validate_pair(path, Some(key), WATERMARK_ANCHOR_DOMAIN, None)?;
            return Ok(None);
        }
        Err(source) => {
            return Err(WatermarkFileError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let mut limited = file.take(MAX_WATERMARK_BYTES as u64);
    let mut bytes = Vec::with_capacity(MAX_WATERMARK_BYTES);
    limited
        .read_to_end(&mut bytes)
        .map_err(|source| WatermarkFileError::Read {
            path: path.to_path_buf(),
            source,
        })?;
    if bytes.len() != WATERMARK_BYTES {
        let reason = if bytes.len() > WATERMARK_BYTES {
            "oversized replay watermark file"
        } else {
            "truncated replay watermark file"
        };
        return Err(WatermarkFileError::Invalid {
            path: path.to_path_buf(),
            reason,
        });
    }
    if bytes[..WATERMARK_MAGIC.len()] != WATERMARK_MAGIC {
        return Err(WatermarkFileError::Invalid {
            path: path.to_path_buf(),
            reason: "unknown replay watermark format version",
        });
    }
    let nonce_start = WATERMARK_MAGIC.len();
    let nonce_end = nonce_start + NONCE_BYTES;
    let tag_end = nonce_end + TAG_BYTES;
    let mut nonce_bytes = [0u8; NONCE_BYTES];
    nonce_bytes.copy_from_slice(&bytes[nonce_start..nonce_end]);
    let nonce = u64::from_be_bytes(nonce_bytes);
    let mut tag = [0u8; TAG_BYTES];
    tag.copy_from_slice(&bytes[nonce_end..tag_end]);
    if !key.verify_watermark(nonce, &tag) {
        return Err(WatermarkFileError::Invalid {
            path: path.to_path_buf(),
            reason: "keyed tag mismatch (tampered file or wrong key)",
        });
    }
    validate_pair(path, Some(key), WATERMARK_ANCHOR_DOMAIN, Some(&bytes))?;
    Ok(Some(nonce))
}

fn write_watermark_file(
    path: &Path,
    key: &ReplicationKey,
    nonce: u64,
) -> Result<(), WatermarkFileError> {
    let mut bytes = Vec::with_capacity(WATERMARK_BYTES);
    bytes.extend_from_slice(&WATERMARK_MAGIC);
    bytes.extend_from_slice(&nonce.to_be_bytes());
    bytes.extend_from_slice(&key.watermark_tag(nonce));
    write_anchored_primary(path, Some(key), WATERMARK_ANCHOR_DOMAIN, &bytes)?;
    Ok(())
}

/// Failure loading, validating or persisting a durable server nonce high-water.
#[derive(Debug, thiserror::Error)]
pub enum ServerNonceFileError {
    #[error("server nonce file {path} could not be read: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid server nonce file {path}: {reason}")]
    Invalid { path: PathBuf, reason: &'static str },
    #[error("server nonce file {path} could not be written: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("server nonce lock {path} stayed busy")]
    Locked { path: PathBuf },
    #[error("invalid server nonce block size {block_size} for {path}")]
    BlockSize { path: PathBuf, block_size: u64 },
    #[error("server nonce space exhausted at {next} for {path}")]
    Exhausted { path: PathBuf, next: u64 },
}

/// A reserved server nonce block `[base, end)` persisted in a high-water file.
///
/// `base` is the first nonce in the block and `end` is the exclusive end.
/// `end` is the persisted high-water: a restart starts at `max(seed, end)` and
/// reserves a fresh block, so every nonce in `base..end` is below the next
/// startup's first nonce while the file persists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerNonceBlock {
    pub base: u64,
    pub end: u64,
}

/// Durable server nonce high-water and block reservation.
///
/// File format (53 bytes, `VXSN\x01`):
/// `magic[5] | base u64 BE | end u64 BE | keyed BLAKE3 tag[32]`, where the
/// tag covers [`SERVER_NONCE_TAG_DOMAIN`], the magic bytes, the base and the
/// end. A missing file starts from the caller's wall-clock seed. On startup
/// [`Self::load_or_reserve`] reads any stored block, chooses
/// `base = max(wall_clock_seed, stored.end)`, reserves `[base, end)` and
/// atomically persists it before returning. [`Self::next_nonce`] serves
/// `base, base + 1, ...` and reserves and persists the next block on
/// exhaustion. Updates use a unique sibling temporary file, `sync_all` and
/// atomic rename while holding a sibling `.lock` file; the current file is
/// re-read under the lock so concurrent servers reserve disjoint blocks. The
/// lock uses the same owner-token format and stale-recovery rule as
/// [`PersistentWatermark`] (mtime age at least 30 seconds); fresh, corrupt or
/// foreign locks are not stolen and a released lock is removed only by its
/// token owner.
///
/// A sibling `.anchor` companion makes primary-only rollback, companion/primary
/// deletion, tamper and torn writes fail closed; unlocked
/// [`Self::read_reserved_block`] bounded-retries transient torn-pair gaps. Full-pair
/// rollback and removal of the whole trusted pair are inherent limits without
/// an external monotonic anchor: restoring both files to an older consistent
/// block can reissue previously served nonces.
impl From<AnchorError> for ServerNonceFileError {
    fn from(error: AnchorError) -> Self {
        let AnchorError { path, kind } = error;
        match kind {
            AnchorErrorKind::Invalid(reason) => Self::Invalid { path, reason },
            AnchorErrorKind::Read(source) => Self::Read { path, source },
            AnchorErrorKind::Write(source) => Self::Write { path, source },
        }
    }
}

#[derive(Debug)]
pub struct ServerNonceCounter {
    path: PathBuf,
    key: ReplicationKey,
    block: ServerNonceBlock,
    next: u64,
    block_size: u64,
}

impl ServerNonceCounter {
    /// Loads any stored high-water, reserves a new block and persists it before
    /// returning the counter positioned at the block base.
    /// # Errors
    /// Rejects corrupt/unreadable/wrong-key files, lock timeouts, write
    /// failures, invalid block sizes and nonce-space exhaustion.
    pub fn load_or_reserve(
        path: impl Into<PathBuf>,
        key: &ReplicationKey,
        wall_clock_seed: u64,
        block_size: u64,
    ) -> Result<Self, ServerNonceFileError> {
        let path = path.into();
        let block = reserve_server_nonce_block(&path, key, wall_clock_seed, block_size)?;
        Ok(Self {
            path,
            key: key.clone(),
            block,
            next: block.base,
            block_size,
        })
    }

    /// Reads the persisted reserved block without modifying the file.
    /// # Errors
    /// Rejects unreadable, malformed, truncated, oversized, tampered or
    /// wrong-key files.
    pub fn read_reserved_block(
        path: &Path,
        key: &ReplicationKey,
    ) -> Result<Option<ServerNonceBlock>, ServerNonceFileError> {
        read_nonce_block_with_retry(path, key)
    }

    /// Currently reserved block.
    #[must_use]
    pub const fn reserved_block(&self) -> ServerNonceBlock {
        self.block
    }

    /// Next nonce that [`Self::next_nonce`] will serve.
    #[must_use]
    pub const fn next_pending(&self) -> u64 {
        self.next
    }

    /// Path of the durable high-water file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the next nonce from the reserved block, reserving and persisting
    /// the next block when the current one is exhausted.
    /// # Errors
    /// Rejects corrupt current files, lock timeouts, write failures and
    /// nonce-space exhaustion.
    pub fn next_nonce(&mut self) -> Result<u64, ServerNonceFileError> {
        if self.next >= self.block.end {
            self.block =
                reserve_server_nonce_block(&self.path, &self.key, self.next, self.block_size)?;
            self.next = self.block.base;
        }
        let value = self.next;
        self.next = self
            .next
            .checked_add(1)
            .ok_or_else(|| ServerNonceFileError::Exhausted {
                path: self.path.clone(),
                next: value,
            })?;
        Ok(value)
    }
}

fn reserve_server_nonce_block(
    path: &Path,
    key: &ReplicationKey,
    minimum_base: u64,
    block_size: u64,
) -> Result<ServerNonceBlock, ServerNonceFileError> {
    if block_size == 0 {
        return Err(ServerNonceFileError::BlockSize {
            path: path.to_path_buf(),
            block_size,
        });
    }
    let _lock = lock_server_nonce(path)?;
    let stored = read_server_nonce_block(path, key)?;
    let base = minimum_base.max(stored.map_or(0, |block| block.end));
    let end = base.saturating_add(block_size);
    if end <= base {
        return Err(ServerNonceFileError::Exhausted {
            path: path.to_path_buf(),
            next: base,
        });
    }
    let block = ServerNonceBlock { base, end };
    write_server_nonce_block(path, key, block)?;
    Ok(block)
}

fn lock_server_nonce(path: &Path) -> Result<SiblingLock, ServerNonceFileError> {
    match acquire_sibling_lock(path, "auth.nonce") {
        Ok(lock) => Ok(lock),
        Err(SiblingLockError::Busy(lock_path)) => {
            Err(ServerNonceFileError::Locked { path: lock_path })
        }
        Err(SiblingLockError::Io(source)) => Err(ServerNonceFileError::Write {
            path: path.to_path_buf(),
            source,
        }),
    }
}

pub(crate) fn read_server_nonce_block(
    path: &Path,
    key: &ReplicationKey,
) -> Result<Option<ServerNonceBlock>, ServerNonceFileError> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            validate_pair(path, Some(key), SERVER_NONCE_ANCHOR_DOMAIN, None)?;
            return Ok(None);
        }
        Err(source) => {
            return Err(ServerNonceFileError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let mut limited = file.take(MAX_SERVER_NONCE_BYTES as u64);
    let mut bytes = Vec::with_capacity(MAX_SERVER_NONCE_BYTES);
    limited
        .read_to_end(&mut bytes)
        .map_err(|source| ServerNonceFileError::Read {
            path: path.to_path_buf(),
            source,
        })?;
    if bytes.len() != SERVER_NONCE_BYTES {
        let reason = if bytes.len() > SERVER_NONCE_BYTES {
            "oversized server nonce file"
        } else {
            "truncated server nonce file"
        };
        return Err(ServerNonceFileError::Invalid {
            path: path.to_path_buf(),
            reason,
        });
    }
    if bytes[..SERVER_NONCE_MAGIC.len()] != SERVER_NONCE_MAGIC {
        return Err(ServerNonceFileError::Invalid {
            path: path.to_path_buf(),
            reason: "unknown server nonce format version",
        });
    }
    let base_start = SERVER_NONCE_MAGIC.len();
    let base_end = base_start + NONCE_BYTES;
    let end_end = base_end + NONCE_BYTES;
    let mut base_bytes = [0u8; NONCE_BYTES];
    base_bytes.copy_from_slice(&bytes[base_start..base_end]);
    let base = u64::from_be_bytes(base_bytes);
    let mut end_bytes = [0u8; NONCE_BYTES];
    end_bytes.copy_from_slice(&bytes[base_end..end_end]);
    let end = u64::from_be_bytes(end_bytes);
    let mut tag = [0u8; TAG_BYTES];
    tag.copy_from_slice(&bytes[end_end..end_end + TAG_BYTES]);
    if !key.verify_server_nonce_tag(base, end, &tag) {
        return Err(ServerNonceFileError::Invalid {
            path: path.to_path_buf(),
            reason: "keyed tag mismatch (tampered file or wrong key)",
        });
    }
    if base >= end {
        return Err(ServerNonceFileError::Invalid {
            path: path.to_path_buf(),
            reason: "reserved nonce block range is empty or inverted",
        });
    }
    validate_pair(path, Some(key), SERVER_NONCE_ANCHOR_DOMAIN, Some(&bytes))?;
    Ok(Some(ServerNonceBlock { base, end }))
}

fn write_server_nonce_block(
    path: &Path,
    key: &ReplicationKey,
    block: ServerNonceBlock,
) -> Result<(), ServerNonceFileError> {
    let mut bytes = Vec::with_capacity(SERVER_NONCE_BYTES);
    bytes.extend_from_slice(&SERVER_NONCE_MAGIC);
    bytes.extend_from_slice(&block.base.to_be_bytes());
    bytes.extend_from_slice(&block.end.to_be_bytes());
    bytes.extend_from_slice(&key.server_nonce_tag(block.base, block.end));
    write_anchored_primary(path, Some(key), SERVER_NONCE_ANCHOR_DOMAIN, &bytes)?;
    Ok(())
}

/// Reads a big-endian `u64` field from an authenticated record prefix.
/// # Errors
/// Rejects offsets whose eight-byte field is absent.
pub fn authenticated_prefix_u64(prefix: &[u8], offset: usize) -> Result<u64, DocumentError> {
    let end = offset
        .checked_add(8)
        .ok_or_else(|| DocumentError::Invalid("truncated authenticated record prefix".into()))?;
    let bytes = prefix
        .get(offset..end)
        .ok_or_else(|| DocumentError::Invalid("truncated authenticated record prefix".into()))?;
    let mut value = [0u8; 8];
    value.copy_from_slice(bytes);
    Ok(u64::from_be_bytes(value))
}

/// Splits the leading session id and server epoch from a scoped authenticated
/// record prefix, returning the remaining family-specific bytes.
/// # Errors
/// Rejects prefixes shorter than [`SCOPED_RECORD_SCOPE_BYTES`].
pub fn scoped_record_scope(prefix: &[u8]) -> Result<(u64, u64, &[u8]), DocumentError> {
    if prefix.len() < SCOPED_RECORD_SCOPE_BYTES {
        return Err(DocumentError::Invalid(
            "truncated scoped authenticated record prefix".into(),
        ));
    }
    Ok((
        authenticated_prefix_u64(prefix, 0)?,
        authenticated_prefix_u64(prefix, 8)?,
        &prefix[SCOPED_RECORD_SCOPE_BYTES..],
    ))
}

/// Builds the leading session id and server epoch scope for a scoped
/// authenticated record prefix.
#[must_use]
pub fn scoped_record_prefix(session_id: u64, epoch: u64, family: &[u8]) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(SCOPED_RECORD_SCOPE_BYTES + family.len());
    prefix.extend_from_slice(&session_id.to_be_bytes());
    prefix.extend_from_slice(&epoch.to_be_bytes());
    prefix.extend_from_slice(family);
    prefix
}

/// Computes the keyed-BLAKE3 tag over `domain || nonce(LE) || prefix || payload`.
#[must_use]
pub fn scoped_record_tag(
    key: &ReplicationKey,
    domain: &[u8],
    nonce: u64,
    prefix: &[u8],
    payload: &[u8],
) -> [u8; 32] {
    key.scoped_record_tag(domain, nonce, prefix, payload)
}

/// Verifies a scoped/domain tag in constant time.
#[must_use]
pub fn verify_scoped_record_tag(
    key: &ReplicationKey,
    domain: &[u8],
    nonce: u64,
    prefix: &[u8],
    payload: &[u8],
    tag: &[u8; 32],
) -> bool {
    tags_equal(&key.scoped_record_tag(domain, nonce, prefix, payload), tag)
}

/// Writes a signed authenticated record: family header, prefix, server nonce,
/// keyed tag, payload length and payload. `max_bytes` bounds the complete
/// record.
/// # Errors
/// Rejects prefix/kind mismatches, non-empty payloads for empty-payload
/// families, oversized records and I/O failures.
pub fn write_authenticated_record(
    writer: &mut impl Write,
    kind: AuthenticatedRecordKind,
    prefix: &[u8],
    nonce: u64,
    payload: &[u8],
    key: &ReplicationKey,
    max_bytes: usize,
) -> Result<(), SceneDeltaStreamError> {
    if prefix.len() != kind.prefix_len() {
        return Err(
            DocumentError::Invalid("authenticated record prefix length mismatch".into()).into(),
        );
    }
    if kind.requires_empty_payload() && !payload.is_empty() {
        return Err(
            DocumentError::Invalid("authenticated record payload must be empty".into()).into(),
        );
    }
    let tag = key.record_tag(kind, nonce, prefix, payload);
    write_authenticated_record_fields(
        writer,
        kind.header(),
        prefix,
        nonce,
        &tag,
        payload,
        max_bytes,
    )
}

/// Reads an authenticated record of `kind`, bounding the complete record by
/// `max_bytes`. A different family header (including any legacy header),
/// truncated record or oversized payload is rejected.
/// # Errors
/// Rejects header mismatches, bad lengths, I/O failures and oversized records.
pub fn read_authenticated_record(
    reader: &mut impl Read,
    kind: AuthenticatedRecordKind,
    max_bytes: usize,
) -> Result<AuthenticatedRecord, SceneDeltaStreamError> {
    let budget = max_bytes
        .checked_sub(authenticated_record_overhead(kind.prefix_len()))
        .ok_or(SceneDeltaStreamError::Length)?;
    let mut header = [0; AUTHENTICATED_HEADER.len()];
    reader.read_exact(&mut header)?;
    if header != kind.header() {
        return Err(DocumentError::Invalid("unexpected authenticated record header".into()).into());
    }
    let mut prefix = vec![0; kind.prefix_len()];
    reader.read_exact(&mut prefix)?;
    let mut nonce = [0; NONCE_BYTES];
    reader.read_exact(&mut nonce)?;
    let mut tag = [0; TAG_BYTES];
    reader.read_exact(&mut tag)?;
    let payload = crate::replication::read_payload(reader, budget, 0)?;
    Ok(AuthenticatedRecord {
        nonce: u64::from_be_bytes(nonce),
        prefix,
        tag,
        payload,
    })
}

pub(crate) fn write_authenticated_record_fields(
    writer: &mut impl Write,
    header: [u8; 5],
    prefix: &[u8],
    nonce: u64,
    tag: &[u8; TAG_BYTES],
    payload: &[u8],
    max_bytes: usize,
) -> Result<(), SceneDeltaStreamError> {
    if header[..AUTHENTICATED_MAGIC.len()] != AUTHENTICATED_MAGIC {
        return Err(DocumentError::Invalid(
            "authenticated record header must start with VXSR".into(),
        )
        .into());
    }
    let budget = max_bytes
        .checked_sub(authenticated_record_overhead(prefix.len()))
        .ok_or(SceneDeltaStreamError::Length)?;
    if payload.len() > budget {
        return Err(SceneDeltaStreamError::Length);
    }
    writer.write_all(&header)?;
    writer.write_all(prefix)?;
    writer.write_all(&nonce.to_be_bytes())?;
    writer.write_all(tag)?;
    crate::replication::write_payload(writer, payload)
}

/// Failure while parsing or reading a replication key file.
#[derive(Debug, thiserror::Error)]
pub enum ReplicationKeyFileError {
    #[error("replication key file I/O: {0}")]
    Io(#[from] io::Error),
    #[error("invalid replication key file: {0}")]
    Format(&'static str),
}

/// Shared replication secret. Keyed BLAKE3 tags every reply.
#[derive(Clone)]
pub struct ReplicationKey([u8; TAG_BYTES]);

impl std::fmt::Debug for ReplicationKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ReplicationKey([redacted])")
    }
}

impl ReplicationKey {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; TAG_BYTES]) -> Self {
        Self(bytes)
    }

    /// Parses the strict key-file encoding: 64 hexadecimal digits optionally
    /// followed by one LF or CRLF line ending, or exactly 32 raw bytes.
    pub fn from_file_bytes(bytes: &[u8]) -> Result<Self, ReplicationKeyFileError> {
        let hex_body = match bytes {
            [body @ .., b'\n'] if body.len() == 2 * TAG_BYTES => Some(body),
            [body @ .., b'\r', b'\n'] if body.len() == 2 * TAG_BYTES => Some(body),
            _ if bytes.len() == 2 * TAG_BYTES => Some(bytes),
            _ => None,
        };
        if let Some(body) = hex_body {
            let mut key = [0u8; TAG_BYTES];
            for (index, pair) in body.chunks_exact(2).enumerate() {
                let high =
                    hex_digit(pair[0]).ok_or(ReplicationKeyFileError::Format(KEY_FILE_FORMAT))?;
                let low =
                    hex_digit(pair[1]).ok_or(ReplicationKeyFileError::Format(KEY_FILE_FORMAT))?;
                key[index] = (high << 4) | low;
            }
            return Ok(Self(key));
        }
        if bytes.len() == TAG_BYTES {
            let mut key = [0u8; TAG_BYTES];
            key.copy_from_slice(bytes);
            return Ok(Self(key));
        }
        Err(ReplicationKeyFileError::Format(KEY_FILE_FORMAT))
    }

    /// Reads a key file with a strict 66-byte cap.
    pub fn read_file(path: &Path) -> Result<Self, ReplicationKeyFileError> {
        let file = std::fs::File::open(path)?;
        let mut limited = file.take(MAX_KEY_FILE_BYTES as u64 + 1);
        let mut bytes = Vec::with_capacity(MAX_KEY_FILE_BYTES + 1);
        limited.read_to_end(&mut bytes)?;
        if bytes.len() > MAX_KEY_FILE_BYTES {
            return Err(ReplicationKeyFileError::Format("key file exceeds 66 bytes"));
        }
        Self::from_file_bytes(&bytes)
    }

    /// Reads a key file when it exists; a missing file returns `Ok(None)`.
    pub fn read_optional_file(path: &Path) -> Result<Option<Self>, ReplicationKeyFileError> {
        match Self::read_file(path) {
            Ok(key) => Ok(Some(key)),
            Err(ReplicationKeyFileError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Generate a key from the operating system or browser random source.
    /// # Errors
    /// If entropy is unavailable, no key is returned.
    pub fn try_generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0u8; TAG_BYTES];
        getrandom::fill(&mut bytes)?;
        Ok(Self(bytes))
    }

    /// Convenience wrapper for hosts that require randomness at startup.
    /// # Panics
    /// If the system random source fails. Interactive hosts should use
    /// [`Self::try_generate`] and leave the session closed on error.
    #[must_use]
    pub fn generate() -> Self {
        Self::try_generate().expect("replication key generation requires system randomness")
    }

    /// Signs an owned snapshot update for the given server nonce.
    /// # Errors
    /// Rejects invalid updates and serialization failures while encoding the
    /// canonical payload bound by the keyed tag.
    pub fn sign(
        &self,
        nonce: u64,
        update: SnapshotUpdate<'_>,
    ) -> Result<AuthenticatedReply, DocumentError> {
        let payload = update.encode_wire()?;
        let tag = self.record_tag(AuthenticatedRecordKind::Snapshot, nonce, &[], &payload);
        Ok(AuthenticatedReply {
            nonce,
            tag,
            update: update.into_owned(),
        })
    }

    fn record_tag(
        &self,
        kind: AuthenticatedRecordKind,
        nonce: u64,
        prefix: &[u8],
        payload: &[u8],
    ) -> [u8; TAG_BYTES] {
        let mut hasher = blake3::Hasher::new_keyed(&self.0);
        hasher.update(kind.domain());
        hasher.update(&nonce.to_le_bytes());
        hasher.update(prefix);
        hasher.update(payload);
        *hasher.finalize().as_bytes()
    }

    pub(crate) fn scoped_record_tag(
        &self,
        domain: &[u8],
        nonce: u64,
        prefix: &[u8],
        payload: &[u8],
    ) -> [u8; TAG_BYTES] {
        let mut hasher = blake3::Hasher::new_keyed(&self.0);
        hasher.update(domain);
        hasher.update(&nonce.to_le_bytes());
        hasher.update(prefix);
        hasher.update(payload);
        *hasher.finalize().as_bytes()
    }

    fn watermark_tag(&self, nonce: u64) -> [u8; TAG_BYTES] {
        let mut hasher = blake3::Hasher::new_keyed(&self.0);
        hasher.update(WATERMARK_TAG_DOMAIN);
        hasher.update(&WATERMARK_MAGIC);
        hasher.update(&nonce.to_be_bytes());
        *hasher.finalize().as_bytes()
    }

    fn verify_watermark(&self, nonce: u64, tag: &[u8; TAG_BYTES]) -> bool {
        tags_equal(&self.watermark_tag(nonce), tag)
    }

    fn server_nonce_tag(&self, base: u64, end: u64) -> [u8; TAG_BYTES] {
        let mut hasher = blake3::Hasher::new_keyed(&self.0);
        hasher.update(SERVER_NONCE_TAG_DOMAIN);
        hasher.update(&SERVER_NONCE_MAGIC);
        hasher.update(&base.to_be_bytes());
        hasher.update(&end.to_be_bytes());
        *hasher.finalize().as_bytes()
    }

    fn verify_server_nonce_tag(&self, base: u64, end: u64, tag: &[u8; TAG_BYTES]) -> bool {
        tags_equal(&self.server_nonce_tag(base, end), tag)
    }

    /// Builds a signed authenticated record for `kind` and the given fields.
    /// Callers must obey the family's payload rules; [`write_authenticated_record`]
    /// and [`Self::verify_record`] enforce them on the wire.
    /// # Errors
    /// Rejects a prefix whose length does not match `kind`.
    pub fn sign_record(
        &self,
        kind: AuthenticatedRecordKind,
        nonce: u64,
        prefix: &[u8],
        payload: &[u8],
    ) -> Result<AuthenticatedRecord, DocumentError> {
        if prefix.len() != kind.prefix_len() {
            return Err(DocumentError::Invalid(
                "authenticated record prefix length mismatch".into(),
            ));
        }
        Ok(AuthenticatedRecord {
            nonce,
            prefix: prefix.to_vec(),
            tag: self.record_tag(kind, nonce, prefix, payload),
            payload: payload.to_vec(),
        })
    }

    /// Verifies an authenticated record for `kind`: keyed tag, domain,
    /// prefix length and empty-payload rules.
    #[must_use]
    pub fn verify_record(
        &self,
        kind: AuthenticatedRecordKind,
        record: &AuthenticatedRecord,
    ) -> bool {
        if record.prefix.len() != kind.prefix_len() {
            return false;
        }
        if kind.requires_empty_payload() && !record.payload.is_empty() {
            return false;
        }
        tags_equal(
            &self.record_tag(kind, record.nonce, &record.prefix, &record.payload),
            &record.tag,
        )
    }

    fn matches_snapshot(
        &self,
        nonce: u64,
        update: &SnapshotUpdate<'_>,
        tag: &[u8; TAG_BYTES],
    ) -> bool {
        let Ok(payload) = update.encode_wire() else {
            return false;
        };
        tags_equal(
            &self.record_tag(AuthenticatedRecordKind::Snapshot, nonce, &[], &payload),
            tag,
        )
    }

    fn matches_prediction(
        &self,
        prediction: &AuthenticatedPredictionReply,
        tag: &[u8; TAG_BYTES],
    ) -> bool {
        let Ok(payload) = prediction.reply.update.encode_wire() else {
            return false;
        };
        let prefix = prediction_prefix(
            prediction.applied_sequence,
            prediction.applied_tick,
            prediction.state_tick,
        );
        tags_equal(
            &self.record_tag(
                AuthenticatedRecordKind::Prediction,
                prediction.reply.nonce,
                &prefix,
                &payload,
            ),
            tag,
        )
    }
}

fn prediction_prefix(
    applied_sequence: u64,
    applied_tick: u64,
    state_tick: u64,
) -> [u8; PREDICTION_PREFIX_BYTES] {
    let mut prefix = [0; PREDICTION_PREFIX_BYTES];
    prefix[..8].copy_from_slice(&applied_sequence.to_be_bytes());
    prefix[8..16].copy_from_slice(&applied_tick.to_be_bytes());
    prefix[16..].copy_from_slice(&state_tick.to_be_bytes());
    prefix
}

pub(crate) fn tags_equal(expected: &[u8; TAG_BYTES], actual: &[u8; TAG_BYTES]) -> bool {
    blake3::Hash::from_bytes(*expected) == blake3::Hash::from_bytes(*actual)
}

pub(crate) fn verify_prediction_auth(
    key: &ReplicationKey,
    prediction: &AuthenticatedPredictionReply,
) -> Result<(), DocumentError> {
    if !key.matches_prediction(prediction, &prediction.reply.tag) {
        return Err(DocumentError::Invalid(
            "replication authentication failed".into(),
        ));
    }
    crate::replication::validate_prediction_ticks(
        prediction.applied_sequence,
        prediction.applied_tick,
        prediction.state_tick,
        &prediction.reply.update,
    )
}

/// Server reply together with its keyed tag and request nonce.
#[derive(Debug)]
pub struct AuthenticatedReply {
    pub nonce: u64,
    pub tag: [u8; TAG_BYTES],
    pub update: SnapshotUpdate<'static>,
}

impl ReplicationServer {
    /// Selects a reply and signs it for `nonce` under `key`.
    /// # Errors
    /// Rejects an empty history or serialization failures.
    pub fn reply_authenticated(
        &self,
        baseline: SnapshotBaseline,
        nonce: u64,
        key: &ReplicationKey,
    ) -> Result<AuthenticatedReply, DocumentError> {
        key.sign(nonce, self.reply(baseline)?)
    }
}

impl AuthenticatedReply {
    /// Writes the snapshot record: header, nonce, tag, payload length and
    /// canonical update payload. `max_bytes` bounds the complete record.
    /// # Errors
    /// Rejects invalid updates, oversized frames and I/O failures.
    pub fn write_frame(
        &self,
        writer: &mut impl Write,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        let payload = self.update.encode_wire()?;
        write_authenticated_record_fields(
            writer,
            AuthenticatedRecordKind::Snapshot.header(),
            &[],
            self.nonce,
            &self.tag,
            &payload,
            max_bytes,
        )
    }

    /// Reads one authenticated frame within `max_bytes`. The tag is checked and
    /// the nonce watermark enforced by [`ReplicationClient::accept_authenticated`].
    /// Non-canonical update payloads are rejected before the tag is checked.
    /// # Errors
    /// Rejects malformed, non-canonical or oversized frames and I/O failures.
    pub fn read_frame(
        reader: &mut impl Read,
        max_bytes: usize,
    ) -> Result<Self, SceneDeltaStreamError> {
        let record =
            read_authenticated_record(reader, AuthenticatedRecordKind::Snapshot, max_bytes)?;
        let update = SnapshotUpdate::decode_wire_payload(&record.payload, max_bytes)?;
        ensure_canonical_payload(&record.payload, &update)?;
        Ok(Self {
            nonce: record.nonce,
            tag: record.tag,
            update,
        })
    }
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn ensure_canonical_payload(
    payload: &[u8],
    update: &SnapshotUpdate<'_>,
) -> Result<(), SceneDeltaStreamError> {
    if update.encode_wire()? != payload {
        return Err(
            DocumentError::Invalid("non-canonical authenticated update payload".into()).into(),
        );
    }
    Ok(())
}

impl PredictionUpdate<'_> {
    /// Writes a prediction record: header, acknowledgement ticks, nonce,
    /// prediction-domain tag, payload length and canonical update payload.
    /// `max_bytes` bounds the complete record.
    /// # Errors
    /// Rejects inconsistent ticks, invalid updates, oversized frames and I/O
    /// failures.
    pub fn write_authenticated_frame(
        &self,
        writer: &mut impl Write,
        nonce: u64,
        key: &ReplicationKey,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        crate::replication::validate_prediction_ticks(
            self.applied_sequence,
            self.applied_tick,
            self.state_tick,
            &self.update,
        )?;
        let payload = self.update.encode_wire()?;
        let prefix = prediction_prefix(self.applied_sequence, self.applied_tick, self.state_tick);
        write_authenticated_record(
            writer,
            AuthenticatedRecordKind::Prediction,
            &prefix,
            nonce,
            &payload,
            key,
            max_bytes,
        )
    }
}

/// Prediction baseline reply carrying an authenticated snapshot update.
#[derive(Debug)]
pub struct AuthenticatedPredictionReply {
    pub applied_sequence: u64,
    pub applied_tick: u64,
    pub state_tick: u64,
    pub reply: AuthenticatedReply,
}

impl AuthenticatedPredictionReply {
    /// Reads a prediction record: header, acknowledgement ticks, nonce, tag,
    /// payload length and canonical update payload. `max_bytes` bounds the
    /// complete record and tick consistency is validated before returning.
    /// The prediction-domain tag is verified by
    /// [`ReplicationClient::accept_authenticated_prediction`]; passing the
    /// nested [`AuthenticatedReply`] to `accept_authenticated` fails due to
    /// tag-domain separation.
    /// # Errors
    /// Rejects malformed or oversized frames, inconsistent ticks and I/O failures.
    pub fn read_frame(
        reader: &mut impl Read,
        max_bytes: usize,
    ) -> Result<Self, SceneDeltaStreamError> {
        let record =
            read_authenticated_record(reader, AuthenticatedRecordKind::Prediction, max_bytes)?;
        let applied_sequence = authenticated_prefix_u64(&record.prefix, 0)?;
        let applied_tick = authenticated_prefix_u64(&record.prefix, 8)?;
        let state_tick = authenticated_prefix_u64(&record.prefix, 16)?;
        let update = SnapshotUpdate::decode_wire_payload(&record.payload, max_bytes)?;
        ensure_canonical_payload(&record.payload, &update)?;
        crate::replication::validate_prediction_ticks(
            applied_sequence,
            applied_tick,
            state_tick,
            &update,
        )?;
        Ok(Self {
            applied_sequence,
            applied_tick,
            state_tick,
            reply: AuthenticatedReply {
                nonce: record.nonce,
                tag: record.tag,
                update,
            },
        })
    }
}

impl ReplicationClient {
    /// Verifies a snapshot reply's keyed tag and a strictly increasing server
    /// nonce before applying the update through the normal digest checks.
    /// Prediction replies use a separate tag domain and are rejected here; use
    /// [`Self::accept_authenticated_prediction`] for them.
    /// # Errors
    /// Rejects bad tags, replayed nonces and all normal update validation errors.
    pub fn accept_authenticated(
        &mut self,
        reply: AuthenticatedReply,
        key: &ReplicationKey,
    ) -> Result<(), DocumentError> {
        if !key.matches_snapshot(reply.nonce, &reply.update, &reply.tag) {
            return Err(DocumentError::Invalid(
                "replication authentication failed".into(),
            ));
        }
        if self.last_nonce().is_some_and(|last| reply.nonce <= last) {
            return Err(DocumentError::Invalid("replication replay detected".into()));
        }
        self.accept(reply.update)?;
        self.set_last_nonce(reply.nonce);
        Ok(())
    }

    /// Reads one authenticated reply frame, verifies its keyed tag and
    /// strictly increasing server nonce, then applies the update.
    /// # Errors
    /// Rejects malformed or oversized frames, bad tags, replayed nonces and
    /// normal update validation errors.
    pub fn accept_authenticated_frame(
        &mut self,
        reader: &mut impl Read,
        key: &ReplicationKey,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        self.accept_authenticated(AuthenticatedReply::read_frame(reader, max_bytes)?, key)?;
        Ok(())
    }

    /// Verifies a prediction reply's prediction-domain tag over the server
    /// nonce, all acknowledgement ticks and the canonical nested update before
    /// validating tick consistency, checking replay and applying the update.
    /// The nested [`AuthenticatedReply`] cannot be accepted through
    /// [`Self::accept_authenticated`] because snapshot and prediction tags use
    /// distinct domains.
    /// # Errors
    /// Rejects bad tags, replayed nonces, inconsistent ticks and normal update
    /// validation errors.
    pub fn accept_authenticated_prediction(
        &mut self,
        prediction: AuthenticatedPredictionReply,
        key: &ReplicationKey,
    ) -> Result<(), DocumentError> {
        verify_prediction_auth(key, &prediction)?;
        if self
            .last_nonce()
            .is_some_and(|last| prediction.reply.nonce <= last)
        {
            return Err(DocumentError::Invalid("replication replay detected".into()));
        }
        let AuthenticatedPredictionReply { reply, .. } = prediction;
        self.accept(reply.update)?;
        self.set_last_nonce(reply.nonce);
        Ok(())
    }

    /// Reads one authenticated prediction frame and verifies it through
    /// [`Self::accept_authenticated_prediction`].
    /// # Errors
    /// Rejects malformed or oversized frames, bad tags, replayed nonces,
    /// inconsistent ticks and normal update validation errors.
    pub fn accept_authenticated_prediction_frame(
        &mut self,
        reader: &mut impl Read,
        key: &ReplicationKey,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        self.accept_authenticated_prediction(
            AuthenticatedPredictionReply::read_frame(reader, max_bytes)?,
            key,
        )?;
        Ok(())
    }
}

/// Owned full snapshot helper for callers signing a snapshot directly.
#[must_use]
pub fn owned_full(snapshot: TickSnapshot) -> SnapshotUpdate<'static> {
    SnapshotUpdate::Full(Cow::Owned(snapshot))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::replication::{
        encode_sibling_lock_token, read_sibling_lock_token, reclaim_guard_path,
        try_acquire_reclaim_guard,
    };
    use crate::{
        AuthenticatedPredictionClient, ComponentRegistry, LoadedScene, ObjectId, SceneDocument,
        SceneObject, SceneSnapshotDelta, TickSnapshot,
    };
    use std::collections::BTreeMap;

    const MIN_UPDATE_PAYLOAD: usize = 5;

    fn document(x: f32) -> SceneDocument {
        SceneDocument {
            version: 1,
            objects: vec![SceneObject {
                id: ObjectId("player".into()),
                parent: None,
                name: String::new(),
                active: true,
                translation: [x, 0.0, 0.0],
                precise_translation_bits: None,
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [1.0; 3],
                components: BTreeMap::new(),
            }],
        }
    }

    fn server() -> ReplicationServer {
        let mut server = ReplicationServer::new(4, 1024 * 1024);
        server
            .publish(TickSnapshot::from_document(1, document(0.0)).unwrap())
            .unwrap();
        server
    }

    #[test]
    fn signed_replies_accept_and_detect_replay() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let server = server();
        let mut client = ReplicationClient::new();
        let reply = server
            .reply_authenticated(client.request(), 1, &key)
            .unwrap();
        let replay = server
            .reply_authenticated(client.request(), 1, &key)
            .unwrap();
        client.accept_authenticated(reply, &key).unwrap();
        assert_eq!(client.confirmed().unwrap().tick, 1);
        assert_eq!(client.last_nonce(), Some(1));
        assert!(client.accept_authenticated(replay, &key).is_err());
    }

    #[test]
    fn wrong_key_and_tampered_nonce_are_rejected() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let other = ReplicationKey::from_bytes([8; 32]);
        let server = server();
        let mut client = ReplicationClient::new();
        let reply = server
            .reply_authenticated(client.request(), 5, &key)
            .unwrap();
        assert!(client.accept_authenticated(reply, &other).is_err());
        let mut reply = server
            .reply_authenticated(client.request(), 5, &key)
            .unwrap();
        reply.nonce = 6;
        assert!(client.accept_authenticated(reply, &key).is_err());
    }

    #[test]
    fn reset_clears_replay_watermark() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let server = server();
        let mut client = ReplicationClient::new();
        let reply = server
            .reply_authenticated(client.request(), 1, &key)
            .unwrap();
        client.accept_authenticated(reply, &key).unwrap();
        client.reset();
        assert_eq!(client.last_nonce(), None);
        let reply = server
            .reply_authenticated(client.request(), 1, &key)
            .unwrap();
        client.accept_authenticated(reply, &key).unwrap();
        assert_eq!(client.confirmed().unwrap().tick, 1);
    }

    fn history_server() -> ReplicationServer {
        let mut server = ReplicationServer::new(8, 1024 * 1024);
        for (tick, x) in [(1, 0.0), (2, 1.0), (3, 2.0)] {
            server
                .publish(TickSnapshot::from_document(tick, document(x)).unwrap())
                .unwrap();
        }
        server
    }

    fn signed_frame(reply: &AuthenticatedReply) -> Vec<u8> {
        let mut bytes = Vec::new();
        reply.write_frame(&mut bytes, 1024 * 1024).unwrap();
        bytes
    }

    fn read_signed(
        bytes: &[u8],
        max_bytes: usize,
    ) -> Result<AuthenticatedReply, SceneDeltaStreamError> {
        let mut reader = bytes;
        AuthenticatedReply::read_frame(&mut reader, max_bytes)
    }

    #[test]
    fn authenticated_frames_roundtrip_full_delta_and_up_to_date() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let server = history_server();

        let mut fresh = ReplicationClient::new();
        let full = server
            .reply_authenticated(fresh.request(), 1, &key)
            .unwrap();
        let full_bytes = signed_frame(&full);
        assert!(full_bytes.starts_with(&AUTHENTICATED_HEADER));
        assert!(full_bytes.len() <= 1024 * 1024);
        let decoded = read_signed(&full_bytes, full_bytes.len()).unwrap();
        fresh.accept_authenticated(decoded, &key).unwrap();
        assert_eq!(fresh.confirmed().unwrap().tick, 3);
        assert_eq!(fresh.last_nonce(), Some(1));
        let mut legacy_reader = full_bytes.as_slice();
        assert!(SnapshotUpdate::read_frame(&mut legacy_reader, full_bytes.len()).is_err());
        let mut legacy_full = Vec::new();
        server
            .reply(SnapshotBaseline::Full)
            .unwrap()
            .write_frame(&mut legacy_full, 1024 * 1024)
            .unwrap();
        let mut legacy_reader = legacy_full.as_slice();
        assert!(AuthenticatedReply::read_frame(&mut legacy_reader, legacy_full.len()).is_err());

        let mut frame_reader = full_bytes.as_slice();
        let mut direct = ReplicationClient::new();
        direct
            .accept_authenticated_frame(&mut frame_reader, &key, full_bytes.len())
            .unwrap();
        assert_eq!(direct.confirmed().unwrap().tick, 3);
        assert_eq!(direct.last_nonce(), Some(1));

        let mut older = ReplicationClient::new();
        older
            .accept(owned_full(
                TickSnapshot::from_document(2, document(1.0)).unwrap(),
            ))
            .unwrap();
        let delta = server
            .reply_authenticated(older.request(), 2, &key)
            .unwrap();
        assert!(matches!(&delta.update, SnapshotUpdate::Delta(_)));
        let delta_bytes = signed_frame(&delta);
        let decoded = read_signed(&delta_bytes, 1024 * 1024).unwrap();
        older.accept_authenticated(decoded, &key).unwrap();
        assert_eq!(older.confirmed().unwrap().tick, 3);
        assert_eq!(older.last_nonce(), Some(2));

        let unchanged = server
            .reply_authenticated(older.request(), 3, &key)
            .unwrap();
        assert!(matches!(&unchanged.update, SnapshotUpdate::UpToDate));
        let unchanged_bytes = signed_frame(&unchanged);
        let decoded = read_signed(&unchanged_bytes, 1024 * 1024).unwrap();
        older.accept_authenticated(decoded, &key).unwrap();
        assert_eq!(older.confirmed().unwrap().tick, 3);
        assert_eq!(older.last_nonce(), Some(3));
    }

    #[test]
    fn authenticated_frame_rejects_wrong_key_tamper_and_replay() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let other = ReplicationKey::from_bytes([8; 32]);
        let server = history_server();
        let reply = server
            .reply_authenticated(SnapshotBaseline::Full, 1, &key)
            .unwrap();
        let bytes = signed_frame(&reply);

        let mut client = ReplicationClient::new();
        let wrong = read_signed(&bytes, 1024 * 1024).unwrap();
        assert!(client.accept_authenticated(wrong, &other).is_err());
        assert_eq!(client.last_nonce(), None);

        let mut tampered_tag = bytes.clone();
        tampered_tag[AUTHENTICATED_HEADER.len() + NONCE_BYTES] ^= 0x80;
        let tampered = read_signed(&tampered_tag, 1024 * 1024).unwrap();
        let error = client.accept_authenticated(tampered, &key).unwrap_err();
        assert!(error.to_string().contains("authentication"));
        assert_eq!(client.last_nonce(), None);

        let mut tampered_nonce = bytes.clone();
        tampered_nonce[AUTHENTICATED_HEADER.len()] ^= 0x01;
        let tampered = read_signed(&tampered_nonce, 1024 * 1024).unwrap();
        assert!(client.accept_authenticated(tampered, &key).is_err());
        assert_eq!(client.last_nonce(), None);

        let mut tampered_payload = bytes.clone();
        let position = tampered_payload
            .iter()
            .enumerate()
            .skip(AUTHENTICATED_OVERHEAD)
            .find_map(|(index, byte)| byte.is_ascii_digit().then_some(index))
            .unwrap();
        tampered_payload[position] = if tampered_payload[position] == b'9' {
            b'8'
        } else {
            tampered_payload[position] + 1
        };
        let tampered_ok = match read_signed(&tampered_payload, 1024 * 1024) {
            Ok(reply) => client.accept_authenticated(reply, &key).is_ok(),
            Err(_) => false,
        };
        assert!(!tampered_ok);
        assert_eq!(client.last_nonce(), None);

        let accepted = read_signed(&bytes, 1024 * 1024).unwrap();
        client.accept_authenticated(accepted, &key).unwrap();
        assert_eq!(client.last_nonce(), Some(1));
        let replay = read_signed(&bytes, 1024 * 1024).unwrap();
        let error = client.accept_authenticated(replay, &key).unwrap_err();
        assert!(error.to_string().contains("replay"));
        assert_eq!(client.last_nonce(), Some(1));
    }

    #[test]
    fn authenticated_frames_reject_truncation_and_oversize() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let server = history_server();
        let reply = server
            .reply_authenticated(SnapshotBaseline::Full, 1, &key)
            .unwrap();
        let bytes = signed_frame(&reply);
        let exact = bytes.len();
        assert!(exact > AUTHENTICATED_OVERHEAD + MIN_UPDATE_PAYLOAD);

        for cut in 0..exact {
            assert!(
                read_signed(&bytes[..cut], exact).is_err(),
                "truncated frame at {cut} bytes must fail"
            );
        }
        assert!(read_signed(&bytes, exact).is_ok());
        assert!(matches!(
            read_signed(&bytes, exact - 1),
            Err(SceneDeltaStreamError::Length)
        ));
        assert!(matches!(
            read_signed(&bytes, AUTHENTICATED_OVERHEAD + MIN_UPDATE_PAYLOAD - 1),
            Err(SceneDeltaStreamError::Length)
        ));

        let mut oversized_length = bytes.clone();
        oversized_length[AUTHENTICATED_OVERHEAD - FRAME_LENGTH_BYTES..AUTHENTICATED_OVERHEAD]
            .copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(matches!(
            read_signed(&oversized_length, exact),
            Err(SceneDeltaStreamError::Length)
        ));

        let mut tampered_header = bytes.clone();
        tampered_header[0] ^= 1;
        assert!(matches!(
            read_signed(&tampered_header, exact),
            Err(SceneDeltaStreamError::Document(_))
        ));

        let mut too_small = Vec::new();
        assert!(matches!(
            reply.write_frame(
                &mut too_small,
                AUTHENTICATED_OVERHEAD + MIN_UPDATE_PAYLOAD - 1
            ),
            Err(SceneDeltaStreamError::Length)
        ));
        assert!(too_small.is_empty());
        assert!(matches!(
            reply.write_frame(&mut Vec::new(), exact - 1),
            Err(SceneDeltaStreamError::Length)
        ));
        let mut written = Vec::new();
        reply.write_frame(&mut written, exact).unwrap();
        assert_eq!(written, bytes);
    }

    fn prediction() -> PredictionUpdate<'static> {
        let server = history_server();
        PredictionUpdate {
            applied_sequence: 2,
            applied_tick: 3,
            state_tick: 3,
            update: server.reply(SnapshotBaseline::Full).unwrap(),
        }
    }

    #[test]
    fn authenticated_prediction_frames_roundtrip_and_reject_tamper() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let prediction = prediction();
        let mut bytes = Vec::new();
        prediction
            .write_authenticated_frame(&mut bytes, 9, &key, 1024 * 1024)
            .unwrap();
        assert!(bytes.starts_with(&AUTHENTICATED_PREDICTION_HEADER));
        let mut legacy_prediction = Vec::new();
        prediction
            .write_frame(&mut legacy_prediction, 1024 * 1024)
            .unwrap();
        assert!(legacy_prediction.starts_with(&PredictionUpdate::HEADER));
        let mut legacy_reader = legacy_prediction.as_slice();
        assert!(
            AuthenticatedPredictionReply::read_frame(&mut legacy_reader, legacy_prediction.len())
                .is_err()
        );
        let mut keyed_reader = bytes.as_slice();
        assert!(PredictionUpdate::read_frame(&mut keyed_reader, bytes.len()).is_err());

        let mut reader = bytes.as_slice();
        let decoded = AuthenticatedPredictionReply::read_frame(&mut reader, bytes.len()).unwrap();
        assert_eq!(decoded.applied_sequence, 2);
        assert_eq!(decoded.applied_tick, 3);
        assert_eq!(decoded.state_tick, 3);
        let mut client = ReplicationClient::new();
        client
            .accept_authenticated_prediction(decoded, &key)
            .unwrap();
        assert_eq!(client.confirmed().unwrap().tick, 3);
        assert_eq!(client.last_nonce(), Some(9));

        let mut frame_reader = bytes.as_slice();
        let mut frame_client = ReplicationClient::new();
        frame_client
            .accept_authenticated_prediction_frame(&mut frame_reader, &key, bytes.len())
            .unwrap();
        assert_eq!(frame_client.confirmed().unwrap().tick, 3);
        assert_eq!(frame_client.last_nonce(), Some(9));

        let mut tampered = bytes.clone();
        let tag_start = AUTHENTICATED_HEADER.len() + PREDICTION_PREFIX_BYTES + NONCE_BYTES;
        tampered[tag_start] ^= 0x80;
        let mut reader = tampered.as_slice();
        let decoded =
            AuthenticatedPredictionReply::read_frame(&mut reader, tampered.len()).unwrap();
        assert!(
            ReplicationClient::new()
                .accept_authenticated_prediction(decoded, &key)
                .is_err()
        );

        let mut replay_reader = bytes.as_slice();
        let replay =
            AuthenticatedPredictionReply::read_frame(&mut replay_reader, bytes.len()).unwrap();
        let error = client
            .accept_authenticated_prediction(replay, &key)
            .unwrap_err();
        assert!(error.to_string().contains("replay"));

        let mut inconsistent = bytes.clone();
        inconsistent[AUTHENTICATED_HEADER.len()..AUTHENTICATED_HEADER.len() + 8]
            .copy_from_slice(&1u64.to_be_bytes());
        inconsistent[AUTHENTICATED_HEADER.len() + 8..AUTHENTICATED_HEADER.len() + 16]
            .copy_from_slice(&0u64.to_be_bytes());
        let mut reader = inconsistent.as_slice();
        assert!(AuthenticatedPredictionReply::read_frame(&mut reader, inconsistent.len()).is_err());

        let mut small = Vec::new();
        assert!(matches!(
            prediction.write_authenticated_frame(
                &mut small,
                9,
                &key,
                authenticated_record_overhead(PREDICTION_PREFIX_BYTES) + MIN_UPDATE_PAYLOAD - 1
            ),
            Err(SceneDeltaStreamError::Length)
        ));
        assert!(small.is_empty());
        let mut reader = bytes.as_slice();
        assert!(matches!(
            AuthenticatedPredictionReply::read_frame(&mut reader, bytes.len() - 1),
            Err(SceneDeltaStreamError::Length)
        ));
    }

    fn rebuild_auth_frame(frame: &[u8], payload: &[u8]) -> Vec<u8> {
        let mut rebuilt = frame[..AUTHENTICATED_OVERHEAD - FRAME_LENGTH_BYTES].to_vec();
        rebuilt.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        rebuilt.extend_from_slice(payload);
        rebuilt
    }

    fn insert_payload_whitespace(frame: &[u8]) -> Vec<u8> {
        let mut payload = frame[AUTHENTICATED_OVERHEAD..].to_vec();
        let brace = payload.iter().position(|&byte| byte == b'{').unwrap();
        payload.insert(brace + 1, b' ');
        rebuild_auth_frame(frame, &payload)
    }

    fn duplicate_tick_key(frame: &[u8]) -> Vec<u8> {
        let payload = &frame[AUTHENTICATED_OVERHEAD..];
        let brace = payload.iter().position(|&byte| byte == b'{').unwrap();
        let mut duplicated = payload[..=brace].to_vec();
        duplicated.extend_from_slice(b"\"tick\":3,");
        duplicated.extend_from_slice(&payload[brace + 1..]);
        rebuild_auth_frame(frame, &duplicated)
    }

    fn rewrite_player_escape(frame: &[u8]) -> Vec<u8> {
        let payload = &frame[AUTHENTICATED_OVERHEAD..];
        let position = payload
            .windows(b"player".len())
            .position(|window| window == b"player")
            .expect("payload contains a player object id");
        let mut rewritten = payload[..position].to_vec();
        rewritten.extend_from_slice(b"play\\u0065r");
        rewritten.extend_from_slice(&payload[position + b"player".len()..]);
        rebuild_auth_frame(frame, &rewritten)
    }

    fn rebuild_prediction_frame(frame: &[u8], payload: &[u8]) -> Vec<u8> {
        let overhead = authenticated_record_overhead(PREDICTION_PREFIX_BYTES);
        let mut rebuilt = frame[..overhead - FRAME_LENGTH_BYTES].to_vec();
        rebuilt.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        rebuilt.extend_from_slice(payload);
        rebuilt
    }

    fn insert_prediction_payload_whitespace(frame: &[u8]) -> Vec<u8> {
        let payload_start = authenticated_record_overhead(PREDICTION_PREFIX_BYTES);
        let mut payload = frame[payload_start..].to_vec();
        let brace = payload.iter().position(|&byte| byte == b'{').unwrap();
        payload.insert(brace + 1, b' ');
        rebuild_prediction_frame(frame, &payload)
    }

    #[test]
    fn authenticated_prediction_tag_covers_prefix_and_is_domain_separated() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let server = history_server();
        let snapshot = server
            .reply_authenticated(SnapshotBaseline::Full, 9, &key)
            .unwrap();
        let prediction = PredictionUpdate {
            applied_sequence: 2,
            applied_tick: 3,
            state_tick: 3,
            update: server.reply(SnapshotBaseline::Full).unwrap(),
        };
        let mut bytes = Vec::new();
        prediction
            .write_authenticated_frame(&mut bytes, 9, &key, 1024 * 1024)
            .unwrap();
        let decoded = {
            let mut reader = bytes.as_slice();
            AuthenticatedPredictionReply::read_frame(&mut reader, bytes.len()).unwrap()
        };

        let mut snapshot_wire = Vec::new();
        snapshot
            .update
            .write_frame(&mut snapshot_wire, 1024 * 1024)
            .unwrap();
        let mut prediction_wire = Vec::new();
        decoded
            .reply
            .update
            .write_frame(&mut prediction_wire, 1024 * 1024)
            .unwrap();
        assert_eq!(snapshot_wire, prediction_wire);
        assert_ne!(
            snapshot.tag, decoded.reply.tag,
            "snapshot and prediction tags must differ by domain"
        );

        let mut nested_client = ReplicationClient::new();
        let mut nested_reader = bytes.as_slice();
        let nested =
            AuthenticatedPredictionReply::read_frame(&mut nested_reader, bytes.len()).unwrap();
        let error = nested_client
            .accept_authenticated(nested.reply, &key)
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "unexpected nested-only error: {error}"
        );
        assert_eq!(nested_client.last_nonce(), None);
        assert!(nested_client.confirmed().is_none());

        for field in 0..3 {
            let mut reader = bytes.as_slice();
            let mut tampered =
                AuthenticatedPredictionReply::read_frame(&mut reader, bytes.len()).unwrap();
            match field {
                0 => tampered.applied_sequence = u64::MAX,
                1 => tampered.applied_tick = 1,
                _ => tampered.state_tick = 4,
            }
            let mut client = ReplicationClient::new();
            let error = client
                .accept_authenticated_prediction(tampered, &key)
                .unwrap_err();
            assert!(
                error.to_string().contains("authentication"),
                "prefix field {field} was not authenticated: {error}"
            );
            assert_eq!(client.last_nonce(), None);
            assert!(client.confirmed().is_none());
        }

        let mut wire = bytes.clone();
        wire[AUTHENTICATED_HEADER.len()..AUTHENTICATED_HEADER.len() + 8]
            .copy_from_slice(&u64::MAX.to_be_bytes());
        wire[AUTHENTICATED_HEADER.len() + 8..AUTHENTICATED_HEADER.len() + 16]
            .copy_from_slice(&1u64.to_be_bytes());
        let mut reader = wire.as_slice();
        let tampered = AuthenticatedPredictionReply::read_frame(&mut reader, wire.len()).unwrap();
        assert!(
            ReplicationClient::new()
                .accept_authenticated_prediction(tampered, &key)
                .is_err()
        );

        let mut reader = bytes.as_slice();
        let valid = AuthenticatedPredictionReply::read_frame(&mut reader, bytes.len()).unwrap();
        let mut client = ReplicationClient::new();
        client.accept_authenticated_prediction(valid, &key).unwrap();
        assert_eq!(client.last_nonce(), Some(9));
        assert_eq!(client.confirmed().unwrap().tick, 3);
    }

    #[test]
    fn authenticated_frames_reject_non_canonical_payloads() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let server = history_server();
        let reply = server
            .reply_authenticated(SnapshotBaseline::Full, 1, &key)
            .unwrap();
        let frame = signed_frame(&reply);

        let mut reader = frame.as_slice();
        let mut client = ReplicationClient::new();
        client
            .accept_authenticated_frame(&mut reader, &key, frame.len())
            .unwrap();
        assert_eq!(client.confirmed().unwrap().tick, 3);

        for (label, altered) in [
            ("whitespace", insert_payload_whitespace(&frame)),
            ("duplicate key", duplicate_tick_key(&frame)),
            ("rewritten escape", rewrite_player_escape(&frame)),
        ] {
            let Err(error) = read_signed(&altered, altered.len()) else {
                panic!("{label} payload must be rejected");
            };
            if label != "duplicate key" {
                assert!(
                    error.to_string().contains("canonical"),
                    "{label} error was {error}"
                );
            }
        }

        // Legacy unauthenticated framing keeps its existing JSON parsing.
        let whitespace = insert_payload_whitespace(&frame);
        let payload = &whitespace[AUTHENTICATED_OVERHEAD..];
        let mut legacy = u32::try_from(payload.len()).unwrap().to_be_bytes().to_vec();
        legacy.extend_from_slice(payload);
        let mut legacy_reader = legacy.as_slice();
        let legacy_update = SnapshotUpdate::read_frame(&mut legacy_reader, legacy.len()).unwrap();
        let mut legacy_client = ReplicationClient::new();
        legacy_client.accept(legacy_update).unwrap();
        assert_eq!(legacy_client.confirmed().unwrap().tick, 3);

        let prediction = prediction();
        let mut prediction_bytes = Vec::new();
        prediction
            .write_authenticated_frame(&mut prediction_bytes, 9, &key, 1024 * 1024)
            .unwrap();
        let mut reader = prediction_bytes.as_slice();
        let mut prediction_client = ReplicationClient::new();
        prediction_client
            .accept_authenticated_prediction(
                AuthenticatedPredictionReply::read_frame(&mut reader, prediction_bytes.len())
                    .unwrap(),
                &key,
            )
            .unwrap();
        let altered_prediction = insert_prediction_payload_whitespace(&prediction_bytes);
        let mut reader = altered_prediction.as_slice();
        let Err(error) =
            AuthenticatedPredictionReply::read_frame(&mut reader, altered_prediction.len())
        else {
            panic!("non-canonical prediction payload must be rejected");
        };
        assert!(
            error.to_string().contains("canonical"),
            "prediction error was {error}"
        );
    }

    fn family_prefix(kind: AuthenticatedRecordKind) -> Vec<u8> {
        (0..kind.prefix_len())
            .map(|index| (index as u8).wrapping_add(0x20))
            .collect()
    }

    fn family_payload(kind: AuthenticatedRecordKind) -> &'static [u8] {
        if kind.requires_empty_payload() {
            b""
        } else {
            b"family-payload"
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one table-driven test covers every authenticated record family"
    )]
    #[test]
    fn authenticated_record_families_cover_framing_domains_and_rules() {
        let key = ReplicationKey::from_bytes([7; 32]);
        let other = ReplicationKey::from_bytes([8; 32]);
        let kinds = [
            AuthenticatedRecordKind::Snapshot,
            AuthenticatedRecordKind::Prediction,
            AuthenticatedRecordKind::Character,
            AuthenticatedRecordKind::Checkpoint,
            AuthenticatedRecordKind::InputAck,
            AuthenticatedRecordKind::AppliedInput,
            AuthenticatedRecordKind::UnsequencedInputAck,
            AuthenticatedRecordKind::ScopedCharacter,
            AuthenticatedRecordKind::ScopedCheckpoint,
            AuthenticatedRecordKind::ScopedInputAck,
            AuthenticatedRecordKind::ScopedAppliedInput,
            AuthenticatedRecordKind::ScopedUnsequencedInputAck,
        ];
        for kind in kinds {
            let prefix = family_prefix(kind);
            let payload = family_payload(kind);
            let mut bytes = Vec::new();
            write_authenticated_record(&mut bytes, kind, &prefix, 42, payload, &key, 4096).unwrap();
            assert!(bytes.starts_with(&kind.header()));
            assert_eq!(
                bytes.len(),
                authenticated_record_overhead(kind.prefix_len()) + payload.len()
            );
            let mut reader = bytes.as_slice();
            let record = read_authenticated_record(&mut reader, kind, bytes.len()).unwrap();
            assert_eq!(record.nonce, 42);
            assert_eq!(record.prefix, prefix);
            assert_eq!(record.payload.as_slice(), payload);
            assert!(key.verify_record(kind, &record));
            assert!(!other.verify_record(kind, &record));
            let mut watermark = NonceWatermark::new();
            watermark.accept_record(&key, kind, &record).unwrap();
            assert_eq!(watermark.last(), Some(42));
            assert!(
                watermark
                    .accept_record(&key, kind, &record)
                    .unwrap_err()
                    .to_string()
                    .contains("replay")
            );

            let mut wrong_header = bytes.clone();
            wrong_header[4] ^= 0x40;
            let mut reader = wrong_header.as_slice();
            assert!(read_authenticated_record(&mut reader, kind, wrong_header.len()).is_err());
            for cut in 0..bytes.len() {
                let mut reader = &bytes[..cut];
                assert!(
                    read_authenticated_record(&mut reader, kind, bytes.len()).is_err(),
                    "kind {kind:?} cut {cut} must fail"
                );
            }
            let mut reader = bytes.as_slice();
            assert!(matches!(
                read_authenticated_record(&mut reader, kind, bytes.len() - 1),
                Err(SceneDeltaStreamError::Length)
            ));
            let mut too_small = Vec::new();
            assert!(matches!(
                write_authenticated_record(
                    &mut too_small,
                    kind,
                    &prefix,
                    42,
                    payload,
                    &key,
                    bytes.len() - 1
                ),
                Err(SceneDeltaStreamError::Length)
            ));
            assert!(too_small.is_empty());

            if !prefix.is_empty() {
                let mut tampered_prefix = bytes.clone();
                tampered_prefix[AUTHENTICATED_HEADER.len()] ^= 0x01;
                let mut reader = tampered_prefix.as_slice();
                let record =
                    read_authenticated_record(&mut reader, kind, tampered_prefix.len()).unwrap();
                assert!(
                    !key.verify_record(kind, &record),
                    "prefix tamper accepted for {kind:?}"
                );
            }
            let mut tampered_nonce = bytes.clone();
            tampered_nonce[AUTHENTICATED_HEADER.len() + kind.prefix_len()] ^= 0x01;
            let mut reader = tampered_nonce.as_slice();
            let record =
                read_authenticated_record(&mut reader, kind, tampered_nonce.len()).unwrap();
            assert!(
                !key.verify_record(kind, &record),
                "nonce tamper accepted for {kind:?}"
            );
            let mut tampered_tag = bytes.clone();
            let tag_offset =
                authenticated_record_overhead(kind.prefix_len()) - FRAME_LENGTH_BYTES - TAG_BYTES;
            tampered_tag[tag_offset] ^= 0x80;
            let mut reader = tampered_tag.as_slice();
            let record = read_authenticated_record(&mut reader, kind, tampered_tag.len()).unwrap();
            assert!(
                !key.verify_record(kind, &record),
                "tag tamper accepted for {kind:?}"
            );
        }

        for (left_kind, right_kind) in [
            (
                AuthenticatedRecordKind::Prediction,
                AuthenticatedRecordKind::Checkpoint,
            ),
            (
                AuthenticatedRecordKind::Character,
                AuthenticatedRecordKind::AppliedInput,
            ),
            (
                AuthenticatedRecordKind::Snapshot,
                AuthenticatedRecordKind::UnsequencedInputAck,
            ),
        ] {
            let prefix = family_prefix(left_kind);
            let payload = b"domain-payload";
            let left = key.sign_record(left_kind, 9, &prefix, payload).unwrap();
            let right = key.sign_record(right_kind, 9, &prefix, payload).unwrap();
            assert_ne!(left.tag, right.tag);
            assert!(!key.verify_record(right_kind, &left));
            assert!(!key.verify_record(left_kind, &right));
        }

        for kind in [
            AuthenticatedRecordKind::InputAck,
            AuthenticatedRecordKind::AppliedInput,
            AuthenticatedRecordKind::UnsequencedInputAck,
        ] {
            let prefix = family_prefix(kind);
            let mut empty_payload = Vec::new();
            assert!(
                write_authenticated_record(&mut empty_payload, kind, &prefix, 1, b"x", &key, 4096)
                    .is_err()
            );
            assert!(empty_payload.is_empty());
            let signed = key.sign_record(kind, 1, &prefix, b"x").unwrap();
            assert!(!key.verify_record(kind, &signed));
            let mut watermark = NonceWatermark::new();
            assert!(watermark.accept_record(&key, kind, &signed).is_err());
            assert_eq!(watermark.last(), None);
        }

        let mut bad_prefix = Vec::new();
        assert!(
            write_authenticated_record(
                &mut bad_prefix,
                AuthenticatedRecordKind::InputAck,
                b"short",
                1,
                b"",
                &key,
                4096
            )
            .is_err()
        );
        let mut raw = Vec::new();
        raw.write_all(b"VXSC\x02").unwrap();
        raw.write_all(&1u64.to_be_bytes()).unwrap();
        raw.write_all(&[0; TAG_BYTES]).unwrap();
        raw.write_all(&0u32.to_be_bytes()).unwrap();
        let mut reader = raw.as_slice();
        assert!(
            read_authenticated_record(&mut reader, AuthenticatedRecordKind::Snapshot, raw.len())
                .is_err()
        );
    }

    fn temp_key_path(name: &str) -> std::path::PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "voxy-scene-auth-{}-{unique}-{name}",
            std::process::id()
        ))
    }

    #[test]
    fn key_file_accepts_hex_and_raw_encodings() {
        let raw = [0xabu8; TAG_BYTES];
        let lowercase = "ab".repeat(TAG_BYTES);
        let uppercase = lowercase.to_ascii_uppercase();
        for text in [
            lowercase.clone(),
            format!("{lowercase}\n"),
            format!("{lowercase}\r\n"),
            uppercase,
        ] {
            assert_eq!(
                ReplicationKey::from_file_bytes(text.as_bytes()).unwrap().0,
                raw
            );
        }
        assert_eq!(ReplicationKey::from_file_bytes(&raw).unwrap().0, raw);
    }

    #[test]
    fn key_file_rejects_malformed_and_oversized_encodings() {
        let cases: Vec<Vec<u8>> = vec![
            Vec::new(),
            vec![b'a'; 31],
            vec![b'a'; 33],
            vec![b'a'; 63],
            vec![b'g'; 64],
            vec![b'a'; 65],
            vec![0xff; 64],
            vec![b'a'; 67],
            vec![b'0'; 256],
            b"ab".repeat(TAG_BYTES).repeat(2),
            b"ab".repeat(TAG_BYTES).into_iter().chain(*b" ").collect(),
        ];
        for bytes in cases {
            assert!(
                ReplicationKey::from_file_bytes(&bytes).is_err(),
                "case length {} must be rejected",
                bytes.len()
            );
        }
    }

    #[test]
    fn key_file_loader_is_bounded_and_optional() {
        let raw = [0x5au8; TAG_BYTES];
        let valid = temp_key_path("valid");
        std::fs::write(&valid, format!("{}\n", "5a".repeat(TAG_BYTES))).unwrap();
        assert_eq!(ReplicationKey::read_file(&valid).unwrap().0, raw);
        assert_eq!(
            ReplicationKey::read_optional_file(&valid)
                .unwrap()
                .unwrap()
                .0,
            raw
        );
        let _ = std::fs::remove_file(&valid);

        let missing = temp_key_path("missing");
        assert!(matches!(
            ReplicationKey::read_file(&missing),
            Err(ReplicationKeyFileError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound
        ));
        assert!(
            ReplicationKey::read_optional_file(&missing)
                .unwrap()
                .is_none()
        );

        let malformed = temp_key_path("malformed");
        std::fs::write(&malformed, b"not a key").unwrap();
        assert!(matches!(
            ReplicationKey::read_file(&malformed),
            Err(ReplicationKeyFileError::Format(_))
        ));
        assert!(ReplicationKey::read_optional_file(&malformed).is_err());
        let _ = std::fs::remove_file(&malformed);

        let oversized = temp_key_path("oversized");
        std::fs::write(&oversized, vec![b'a'; 4096]).unwrap();
        assert!(matches!(
            ReplicationKey::read_file(&oversized),
            Err(ReplicationKeyFileError::Format(_))
        ));
        let _ = std::fs::remove_file(&oversized);

        let raw_path = temp_key_path("raw");
        std::fs::write(&raw_path, raw.as_slice()).unwrap();
        assert_eq!(ReplicationKey::read_file(&raw_path).unwrap().0, raw);
        let _ = std::fs::remove_file(&raw_path);
    }

    fn temp_watermark_dir(name: &str) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voxy-scene-watermark-{}-{unique}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn watermark_file_bytes(key: &ReplicationKey, nonce: u64) -> Vec<u8> {
        let mut bytes = WATERMARK_MAGIC.to_vec();
        bytes.extend_from_slice(&nonce.to_be_bytes());
        bytes.extend_from_slice(&key.watermark_tag(nonce));
        bytes
    }

    #[test]
    fn persistent_watermark_roundtrips_and_enforces_monotonic_updates() {
        let dir = temp_watermark_dir("roundtrip");
        let path = dir.join("auth.watermark");
        let key = ReplicationKey::from_bytes([0x61; 32]);
        let other = ReplicationKey::from_bytes([0x62; 32]);
        let mut watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert_eq!(watermark.last(), None);
        assert_eq!(watermark.path(), path);
        assert!(!path.exists());
        assert!(watermark.check(10).is_ok());

        watermark.accept(10).unwrap();
        assert_eq!(watermark.last(), Some(10));
        let written = std::fs::read(&path).unwrap();
        assert_eq!(written, watermark_file_bytes(&key, 10));
        assert_eq!(written.len(), WATERMARK_BYTES);
        assert!(
            watermark
                .check(10)
                .unwrap_err()
                .to_string()
                .contains("replay")
        );
        assert!(watermark.check(9).is_err());
        assert!(watermark.check(11).is_ok());
        assert!(
            watermark
                .accept(10)
                .unwrap_err()
                .to_string()
                .contains("replay")
        );
        assert!(watermark.accept(9).is_err());
        watermark.accept(11).unwrap();
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(11)
        );
        assert!(
            PersistentWatermark::load(&path, &other).is_err(),
            "watermark must be bound to its key"
        );

        // A concurrent invocation advancing the file is observed under the lock.
        let mut second = PersistentWatermark::load(&path, &key).unwrap();
        second.accept(20).unwrap();
        let error = watermark.accept(20).unwrap_err();
        assert!(error.to_string().contains("replay"));
        assert_eq!(watermark.last(), Some(11));
        watermark.accept(21).unwrap();
        assert_eq!(watermark.last(), Some(21));
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(21)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn persistent_watermark_rejects_malformed_truncated_oversized_and_tampered_files() {
        let dir = temp_watermark_dir("invalid");
        let key = ReplicationKey::from_bytes([0x63; 32]);
        let other = ReplicationKey::from_bytes([0x64; 32]);
        let valid = watermark_file_bytes(&key, 20);
        let mut oversized = valid.clone();
        oversized.push(0);
        let mut bad_magic = valid.clone();
        bad_magic[0] ^= 0x01;
        let mut rolled_back = valid.clone();
        rolled_back[5..13].copy_from_slice(&10_u64.to_be_bytes());
        let mut tampered_tag = valid.clone();
        tampered_tag[WATERMARK_BYTES - 1] ^= 0x80;
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", Vec::new()),
            ("truncated", valid[..WATERMARK_BYTES - 1].to_vec()),
            ("oversized", oversized),
            ("magic", bad_magic),
            ("rollback", rolled_back),
            ("tag", tampered_tag),
        ];
        for (name, bytes) in cases {
            let path = dir.join(format!("{name}.watermark"));
            std::fs::write(&path, &bytes).unwrap();
            let error = PersistentWatermark::load(&path, &key).unwrap_err();
            assert!(
                matches!(error, WatermarkFileError::Invalid { .. }),
                "{name} must be invalid, got {error}"
            );
            assert_eq!(
                std::fs::read(&path).unwrap(),
                bytes,
                "loading {name} must not rewrite the file"
            );
        }
        let wrong_key = dir.join("wrong-key.watermark");
        std::fs::write(&wrong_key, &valid).unwrap();
        assert!(matches!(
            PersistentWatermark::load(&wrong_key, &other).unwrap_err(),
            WatermarkFileError::Invalid { .. }
        ));
        let directory = dir.join("directory.watermark");
        std::fs::create_dir(&directory).unwrap();
        assert!(PersistentWatermark::load(&directory, &key).is_err());
        let huge = dir.join("huge.watermark");
        std::fs::write(&huge, vec![0; 1024 * 1024]).unwrap();
        assert!(PersistentWatermark::load(&huge, &key).is_err());

        // A file corrupted after load is rejected at accept without overwriting it.
        let corrupt = dir.join("corrupt.watermark");
        let mut watermark = PersistentWatermark::load(&corrupt, &key).unwrap();
        watermark.accept(5).unwrap();
        std::fs::write(&corrupt, b"corrupt").unwrap();
        let error = watermark.accept(6).unwrap_err();
        assert!(matches!(error, WatermarkFileError::Invalid { .. }));
        assert_eq!(std::fs::read(&corrupt).unwrap(), b"corrupt");
        assert_eq!(watermark.last(), Some(5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn persistent_watermark_write_failures_and_lock_timeouts_fail_closed() {
        let dir = temp_watermark_dir("failing");
        let key = ReplicationKey::from_bytes([0x65; 32]);

        let missing_parent = dir.join("missing-parent");
        let path = missing_parent.join("auth.watermark");
        let mut watermark = PersistentWatermark::load(&path, &key).unwrap();
        let error = watermark.accept(5).unwrap_err();
        assert!(
            matches!(error, WatermarkFileError::Write { .. }),
            "unexpected error: {error}"
        );
        assert_eq!(watermark.last(), None);
        assert!(!missing_parent.exists());

        let path = dir.join("locked.watermark");
        let mut watermark = PersistentWatermark::load(&path, &key).unwrap();
        watermark.accept(10).unwrap();
        let before = std::fs::read(&path).unwrap();
        let lock = dir.join("locked.watermark.lock");
        std::fs::write(&lock, b"").unwrap();
        let error = watermark.accept(20).unwrap_err();
        assert!(
            matches!(error, WatermarkFileError::Locked { .. }),
            "unexpected error: {error}"
        );
        assert_eq!(watermark.last(), Some(10));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_file(&lock).unwrap();
        watermark.accept(20).unwrap();
        assert_eq!(watermark.last(), Some(20));

        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| {
                std::path::Path::new(name)
                    .extension()
                    .is_some_and(|extension| {
                        extension.eq_ignore_ascii_case("tmp")
                            || extension.eq_ignore_ascii_case("lock")
                    })
            })
            .collect();
        assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn persistent_watermark_concurrent_invocations_keep_the_maximum() {
        let dir = temp_watermark_dir("concurrent");
        let key = ReplicationKey::from_bytes([0x66; 32]);
        let path = dir.join("auth.watermark");
        let mut initial = PersistentWatermark::load(&path, &key).unwrap();
        initial.accept(100).unwrap();

        let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
        let handles: Vec<_> = (0..8_u64)
            .map(|index| {
                let path = path.clone();
                let key = key.clone();
                let barrier = std::sync::Arc::clone(&barrier);
                std::thread::spawn(move || {
                    let mut watermark = PersistentWatermark::load(&path, &key).unwrap();
                    barrier.wait();
                    watermark.accept(200 + index)
                })
            })
            .collect();
        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert!(results.iter().any(std::result::Result::is_ok));
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(207)
        );

        // Race for the same nonce: only one invocation may advance.
        let path = dir.join("duplicate.watermark");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let path = path.clone();
                let key = key.clone();
                let barrier = std::sync::Arc::clone(&barrier);
                std::thread::spawn(move || {
                    let mut watermark = PersistentWatermark::load(&path, &key).unwrap();
                    barrier.wait();
                    watermark.accept(500)
                })
            })
            .collect();
        let results: Vec<_> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(500)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp_server_nonce_dir(name: &str) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voxy-scene-server-nonce-{}-{unique}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn server_nonce_bytes(key: &ReplicationKey, base: u64, end: u64) -> Vec<u8> {
        let mut bytes = SERVER_NONCE_MAGIC.to_vec();
        bytes.extend_from_slice(&base.to_be_bytes());
        bytes.extend_from_slice(&end.to_be_bytes());
        bytes.extend_from_slice(&key.server_nonce_tag(base, end));
        bytes
    }

    #[test]
    fn server_nonce_file_reserves_blocks_and_survives_restarts() {
        let dir = temp_server_nonce_dir("restart");
        let path = dir.join("auth.nonce");
        let key = ReplicationKey::from_bytes([0x67; 32]);
        let other = ReplicationKey::from_bytes([0x68; 32]);
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            None
        );
        assert!(!path.exists());

        let mut counter = ServerNonceCounter::load_or_reserve(&path, &key, 100, 3).unwrap();
        assert_eq!(
            counter.reserved_block(),
            ServerNonceBlock {
                base: 100,
                end: 103
            }
        );
        assert_eq!(counter.next_pending(), 100);
        assert_eq!(counter.path(), path);
        let written = std::fs::read(&path).unwrap();
        assert_eq!(written, server_nonce_bytes(&key, 100, 103));
        assert_eq!(written.len(), SERVER_NONCE_BYTES);
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            Some(ServerNonceBlock {
                base: 100,
                end: 103
            })
        );
        assert!(matches!(
            ServerNonceCounter::read_reserved_block(&path, &other),
            Err(ServerNonceFileError::Invalid { .. })
        ));

        let served: Vec<u64> = (0..3).map(|_| counter.next_nonce().unwrap()).collect();
        assert_eq!(served, [100, 101, 102]);
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            Some(ServerNonceBlock {
                base: 100,
                end: 103
            }),
            "serving inside a block must not rewrite the file"
        );
        assert_eq!(counter.next_nonce().unwrap(), 103);
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            Some(ServerNonceBlock {
                base: 103,
                end: 106
            })
        );
        assert_eq!(counter.next_nonce().unwrap(), 104);
        assert_eq!(counter.next_pending(), 105);

        // A low wall-clock seed after restart still starts above the high-water.
        drop(counter);
        let mut restarted = ServerNonceCounter::load_or_reserve(&path, &key, 1, 3).unwrap();
        assert_eq!(
            restarted.reserved_block(),
            ServerNonceBlock {
                base: 106,
                end: 109
            }
        );
        assert_eq!(restarted.next_nonce().unwrap(), 106);

        // An injected future high-water wins over the wall-clock seed.
        let mut future = ServerNonceCounter::load_or_reserve(&path, &key, 1_000_000, 3).unwrap();
        assert_eq!(
            future.reserved_block(),
            ServerNonceBlock {
                base: 1_000_000,
                end: 1_000_003
            }
        );
        assert_eq!(future.next_nonce().unwrap(), 1_000_000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_nonce_file_rejects_malformed_tampered_and_invalid_ranges() {
        let dir = temp_server_nonce_dir("invalid");
        let key = ReplicationKey::from_bytes([0x69; 32]);
        let other = ReplicationKey::from_bytes([0x6a; 32]);
        let valid = server_nonce_bytes(&key, 200, 210);
        let mut oversized = valid.clone();
        oversized.push(0);
        let mut bad_magic = valid.clone();
        bad_magic[0] ^= 0x01;
        let mut tampered_base = valid.clone();
        tampered_base[5] ^= 0x80;
        let mut tampered_end = valid.clone();
        tampered_end[13] ^= 0x80;
        let mut tampered_tag = valid.clone();
        tampered_tag[SERVER_NONCE_BYTES - 1] ^= 0x80;
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("empty", Vec::new()),
            ("truncated", valid[..SERVER_NONCE_BYTES - 1].to_vec()),
            ("oversized", oversized),
            ("magic", bad_magic),
            ("base", tampered_base),
            ("end", tampered_end),
            ("tag", tampered_tag),
            ("zero-width", server_nonce_bytes(&key, 5, 5)),
            ("inverted", server_nonce_bytes(&key, 10, 5)),
        ];
        for (name, bytes) in cases {
            let path = dir.join(format!("{name}.nonce"));
            std::fs::write(&path, &bytes).unwrap();
            let error = ServerNonceCounter::read_reserved_block(&path, &key).unwrap_err();
            assert!(
                matches!(error, ServerNonceFileError::Invalid { .. }),
                "{name} must be invalid, got {error}"
            );
            let error = ServerNonceCounter::load_or_reserve(&path, &key, 0, 4).unwrap_err();
            assert!(matches!(error, ServerNonceFileError::Invalid { .. }));
            assert_eq!(
                std::fs::read(&path).unwrap(),
                bytes,
                "loading {name} must not rewrite the file"
            );
        }
        let wrong_key = dir.join("wrong-key.nonce");
        std::fs::write(&wrong_key, &valid).unwrap();
        assert!(matches!(
            ServerNonceCounter::read_reserved_block(&wrong_key, &other).unwrap_err(),
            ServerNonceFileError::Invalid { .. }
        ));
        let directory = dir.join("directory.nonce");
        std::fs::create_dir(&directory).unwrap();
        assert!(ServerNonceCounter::read_reserved_block(&directory, &key).is_err());
        assert!(ServerNonceCounter::load_or_reserve(&directory, &key, 0, 4).is_err());
        let huge = dir.join("huge.nonce");
        std::fs::write(&huge, vec![0; 1024 * 1024]).unwrap();
        assert!(ServerNonceCounter::read_reserved_block(&huge, &key).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_nonce_file_write_failures_and_lock_timeouts_fail_closed() {
        let dir = temp_server_nonce_dir("failing");
        let key = ReplicationKey::from_bytes([0x6b; 32]);
        let missing_parent = dir.join("missing");
        let path = missing_parent.join("auth.nonce");
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            None
        );
        let error = ServerNonceCounter::load_or_reserve(&path, &key, 100, 4).unwrap_err();
        assert!(
            matches!(error, ServerNonceFileError::Write { .. }),
            "unexpected error: {error}"
        );
        assert!(!missing_parent.exists());

        let zero = dir.join("zero.nonce");
        let error = ServerNonceCounter::load_or_reserve(&zero, &key, 100, 0).unwrap_err();
        assert!(
            matches!(error, ServerNonceFileError::BlockSize { block_size: 0, .. }),
            "unexpected error: {error}"
        );
        assert!(!zero.exists());

        let path = dir.join("locked.nonce");
        let mut counter = ServerNonceCounter::load_or_reserve(&path, &key, 10, 4).unwrap();
        counter.next_nonce().unwrap();
        let before = std::fs::read(&path).unwrap();
        let lock = dir.join("locked.nonce.lock");
        std::fs::create_dir(&lock).unwrap();
        let error = ServerNonceCounter::load_or_reserve(&path, &key, 20, 4).unwrap_err();
        assert!(
            matches!(error, ServerNonceFileError::Locked { .. }),
            "unexpected error: {error}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_dir(&lock).unwrap();
        let next = ServerNonceCounter::load_or_reserve(&path, &key, 20, 4).unwrap();
        assert_eq!(
            next.reserved_block(),
            ServerNonceBlock { base: 20, end: 24 }
        );
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| {
                std::path::Path::new(name)
                    .extension()
                    .is_some_and(|extension| {
                        extension.eq_ignore_ascii_case("tmp")
                            || extension.eq_ignore_ascii_case("lock")
                    })
            })
            .collect();
        assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_nonce_block_exhaustion_and_near_maximum_handling() {
        let dir = temp_server_nonce_dir("exhaustion");
        let key = ReplicationKey::from_bytes([0x6c; 32]);
        let path = dir.join("auth.nonce");
        let mut counter = ServerNonceCounter::load_or_reserve(&path, &key, 50, 2).unwrap();
        assert_eq!(counter.next_nonce().unwrap(), 50);
        assert_eq!(counter.next_nonce().unwrap(), 51);
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            Some(ServerNonceBlock { base: 50, end: 52 })
        );
        assert_eq!(counter.next_nonce().unwrap(), 52);
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            Some(ServerNonceBlock { base: 52, end: 54 })
        );
        assert_eq!(counter.next_nonce().unwrap(), 53);
        assert_eq!(counter.next_nonce().unwrap(), 54);
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            Some(ServerNonceBlock { base: 54, end: 56 })
        );
        assert_eq!(counter.next_nonce().unwrap(), 55);
        drop(counter);

        let mut restarted = ServerNonceCounter::load_or_reserve(&path, &key, 10, 2).unwrap();
        assert_eq!(
            restarted.reserved_block(),
            ServerNonceBlock { base: 56, end: 58 }
        );
        assert_eq!(restarted.next_nonce().unwrap(), 56);
        assert_eq!(restarted.next_nonce().unwrap(), 57);

        let edge = dir.join("edge.nonce");
        let mut edge_counter =
            ServerNonceCounter::load_or_reserve(&edge, &key, u64::MAX - 3, 8).unwrap();
        assert_eq!(
            edge_counter.reserved_block(),
            ServerNonceBlock {
                base: u64::MAX - 3,
                end: u64::MAX
            }
        );
        assert_eq!(edge_counter.next_nonce().unwrap(), u64::MAX - 3);
        assert_eq!(edge_counter.next_nonce().unwrap(), u64::MAX - 2);
        assert_eq!(edge_counter.next_nonce().unwrap(), u64::MAX - 1);
        let error = edge_counter.next_nonce().unwrap_err();
        assert!(matches!(error, ServerNonceFileError::Exhausted { .. }));
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&edge, &key).unwrap(),
            Some(ServerNonceBlock {
                base: u64::MAX - 3,
                end: u64::MAX
            })
        );
        let error = ServerNonceCounter::load_or_reserve(&edge, &key, 0, 1).unwrap_err();
        assert!(matches!(error, ServerNonceFileError::Exhausted { .. }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn server_nonce_concurrent_reservations_are_disjoint_and_ordered() {
        let dir = temp_server_nonce_dir("concurrent");
        let key = ReplicationKey::from_bytes([0x6d; 32]);
        let path = dir.join("auth.nonce");
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(6));
        let handles: Vec<_> = (0..6)
            .map(|_| {
                let path = path.clone();
                let key = key.clone();
                let barrier = std::sync::Arc::clone(&barrier);
                std::thread::spawn(move || {
                    barrier.wait();
                    let mut counter =
                        ServerNonceCounter::load_or_reserve(&path, &key, 100, 4).unwrap();
                    let block = counter.reserved_block();
                    let first = counter.next_nonce().unwrap();
                    (block, first)
                })
            })
            .collect();
        let mut reserved: Vec<(ServerNonceBlock, u64)> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .collect();
        reserved.sort_unstable_by_key(|(block, _)| block.base);
        for (index, (block, first)) in reserved.iter().enumerate() {
            let base = 100 + 4 * index as u64;
            assert_eq!(
                *block,
                ServerNonceBlock {
                    base,
                    end: base + 4
                }
            );
            assert_eq!(*first, base);
        }
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&path, &key).unwrap(),
            Some(ServerNonceBlock {
                base: 120,
                end: 124
            })
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn authenticated_prediction_frame(
        prediction: &PredictionUpdate<'_>,
        nonce: u64,
        key: &ReplicationKey,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        prediction
            .write_authenticated_frame(&mut bytes, nonce, key, 1024 * 1024)
            .unwrap();
        bytes
    }

    fn decode_authenticated_prediction(bytes: &[u8]) -> AuthenticatedPredictionReply {
        let mut reader = bytes;
        AuthenticatedPredictionReply::read_frame(&mut reader, bytes.len()).unwrap()
    }

    fn server_prediction_frame(
        server: &ReplicationServer,
        baseline: SnapshotBaseline,
        applied: (u64, u64),
        state_tick: u64,
        nonce: u64,
        key: &ReplicationKey,
    ) -> Vec<u8> {
        let update = server.reply(baseline).unwrap();
        let prediction = PredictionUpdate {
            applied_sequence: applied.0,
            applied_tick: applied.1,
            state_tick,
            update,
        };
        authenticated_prediction_frame(&prediction, nonce, key)
    }

    fn prediction_request_bytes(baseline: SnapshotBaseline) -> Vec<u8> {
        let mut bytes = Vec::new();
        PredictionUpdate::write_request(baseline, &mut bytes).unwrap();
        bytes
    }

    fn persistent_last(path: &std::path::Path, key: &ReplicationKey) -> Option<u64> {
        PersistentWatermark::load(path, key).unwrap().last()
    }

    fn player_x(scene: &LoadedScene) -> f32 {
        let player = scene
            .resolve(&ObjectId("player".into()))
            .expect("player object");
        scene
            .graph
            .local(player)
            .expect("player transform")
            .translation
            .x
    }

    struct MemoryDuplex {
        written: Vec<u8>,
        reply: Vec<u8>,
        read: usize,
    }

    impl MemoryDuplex {
        fn with_reply(reply: Vec<u8>) -> Self {
            Self {
                written: Vec::new(),
                reply,
                read: 0,
            }
        }
    }

    impl Write for MemoryDuplex {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.written.extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Read for MemoryDuplex {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.read >= self.reply.len() {
                return Ok(0);
            }
            let count = buffer.len().min(self.reply.len() - self.read);
            buffer[..count].copy_from_slice(&self.reply[self.read..self.read + count]);
            self.read += count;
            Ok(count)
        }
    }

    #[test]
    fn authenticated_prediction_client_full_delta_uptodate_and_replay_pending() {
        let key = ReplicationKey::from_bytes([0x31; 32]);
        let server = history_server();
        let latest = TickSnapshot::from_document(3, document(2.0)).unwrap();
        let registry = ComponentRegistry::default();
        let mut client = AuthenticatedPredictionClient::new(key.clone());
        assert_eq!(client.baseline(), SnapshotBaseline::Full);
        assert_eq!(client.confirmed_state(), None);
        assert_eq!(client.state_tick(), None);
        assert_eq!(client.applied_input(), (0, 0));
        assert_eq!(client.last_nonce(), None);
        assert_eq!(client.persistent_last(), None);

        let full = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 10, &key);
        let scene = client
            .accept_frame(&mut full.as_slice(), full.len(), &registry, 8)
            .unwrap()
            .expect("full scene");
        assert_eq!(player_x(&scene), 2.0);
        assert_eq!(
            client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(client.state_tick(), Some(3));
        assert_eq!(client.applied_input(), (1, 2));
        assert_eq!(client.last_nonce(), Some(10));
        assert_eq!(
            client.baseline(),
            SnapshotBaseline::Confirmed {
                tick: latest.tick,
                state_crc32c: latest.state_crc32c,
            }
        );

        let up_to_date = server_prediction_frame(&server, client.baseline(), (2, 3), 3, 11, &key);
        assert!(
            client
                .accept_frame(&mut up_to_date.as_slice(), up_to_date.len(), &registry, 8)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(client.applied_input(), (2, 3));
        assert_eq!(client.last_nonce(), Some(11));

        // Delta from a retained tick-2 baseline.
        let mut delta_client = AuthenticatedPredictionClient::new(key.clone());
        let tick2 = TickSnapshot::from_document(2, document(1.0)).unwrap();
        let full2 = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 0,
                applied_tick: 0,
                state_tick: 2,
                update: SnapshotUpdate::Full(Cow::Owned(tick2)),
            },
            20,
            &key,
        );
        let scene = delta_client
            .accept_frame(&mut full2.as_slice(), full2.len(), &registry, 8)
            .unwrap()
            .expect("full tick-2 scene");
        assert_eq!(player_x(&scene), 1.0);
        let delta = server_prediction_frame(&server, delta_client.baseline(), (1, 3), 3, 21, &key);
        let scene = delta_client
            .accept_frame(&mut delta.as_slice(), delta.len(), &registry, 8)
            .unwrap()
            .expect("delta scene");
        assert_eq!(player_x(&scene), 2.0);
        assert_eq!(
            delta_client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(delta_client.applied_input(), (1, 3));
        assert_eq!(delta_client.last_nonce(), Some(21));

        let predicted = delta_client
            .replay_pending(
                &registry,
                8,
                &[(1, 100.0_f32), (2, 1.0_f32)],
                1,
                |scene, movement| {
                    let player = scene.resolve(&ObjectId("player".into())).unwrap();
                    let mut transform = scene.graph.local(player)?;
                    transform.translation.x += movement;
                    scene.graph.set_local(player, transform)?;
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(player_x(&predicted), 3.0);
        assert!(
            delta_client
                .replay_pending(&registry, 8, &[(3, ())], 1, |_, ()| Ok(()))
                .is_err()
        );
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one matrix-style test rejects stale acks, stale state ticks, mismatched delta baselines, divergent same-tick fulls and baselines while checking recovery"
    )]
    #[test]
    fn authenticated_prediction_client_rejects_stale_ack_state_and_divergent_full() {
        let key = ReplicationKey::from_bytes([0x32; 32]);
        let server = history_server();
        let latest = TickSnapshot::from_document(3, document(2.0)).unwrap();
        let registry = ComponentRegistry::default();
        let mut client = AuthenticatedPredictionClient::new(key.clone());
        let full = server_prediction_frame(&server, SnapshotBaseline::Full, (2, 3), 3, 10, &key);
        client
            .accept_frame(&mut full.as_slice(), full.len(), &registry, 8)
            .unwrap();
        let expected_state = Some((latest.tick, latest.state_crc32c));
        let check_unchanged = |client: &AuthenticatedPredictionClient| {
            assert_eq!(client.confirmed_state(), expected_state);
            assert_eq!(client.applied_input(), (2, 3));
            assert_eq!(client.last_nonce(), Some(10));
        };

        for (sequence, tick, nonce, label) in [
            (1, 2, 11, "lower sequence"),
            (2, 2, 12, "same sequence at a different tick"),
            (3, 3, 13, "higher sequence at the same tick"),
        ] {
            let reply = authenticated_prediction_frame(
                &PredictionUpdate {
                    applied_sequence: sequence,
                    applied_tick: tick,
                    state_tick: 3,
                    update: SnapshotUpdate::UpToDate,
                },
                nonce,
                &key,
            );
            let error = client
                .accept_frame(&mut reply.as_slice(), reply.len(), &registry, 8)
                .unwrap_err();
            assert!(
                error.to_string().contains("stale prediction reply"),
                "{label} must be stale: {error}"
            );
            check_unchanged(&client);
        }

        // A stale state tick with an unchanged acknowledgement.
        let mut stale_state = AuthenticatedPredictionClient::new(key.clone());
        let initial = server_prediction_frame(&server, SnapshotBaseline::Full, (0, 0), 3, 20, &key);
        stale_state
            .accept_frame(&mut initial.as_slice(), initial.len(), &registry, 8)
            .unwrap();
        let older = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 0,
                applied_tick: 0,
                state_tick: 2,
                update: SnapshotUpdate::UpToDate,
            },
            21,
            &key,
        );
        let error = stale_state
            .accept_frame(&mut older.as_slice(), older.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("stale prediction reply"),
            "older state tick must be stale: {error}"
        );
        assert_eq!(stale_state.confirmed_state(), expected_state);
        assert_eq!(stale_state.last_nonce(), Some(20));

        // Delta whose base is not the confirmed baseline.
        let mismatched = SceneSnapshotDelta::diff(
            &TickSnapshot::from_document(1, document(0.0)).unwrap(),
            &TickSnapshot::from_document(4, document(3.0)).unwrap(),
        );
        let delta_reply = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 3,
                applied_tick: 4,
                state_tick: 4,
                update: SnapshotUpdate::Delta(mismatched),
            },
            14,
            &key,
        );
        let error = client
            .accept_frame(&mut delta_reply.as_slice(), delta_reply.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("prediction reply does not match the confirmed baseline"),
            "unexpected delta baseline error: {error}"
        );
        check_unchanged(&client);

        // Divergent same-tick full snapshot.
        let divergent = TickSnapshot::from_document(3, document(99.0)).unwrap();
        let divergent_reply = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 2,
                applied_tick: 3,
                state_tick: 3,
                update: SnapshotUpdate::Full(Cow::Owned(divergent)),
            },
            15,
            &key,
        );
        let error = client
            .accept_frame(
                &mut divergent_reply.as_slice(),
                divergent_reply.len(),
                &registry,
                8,
            )
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("authoritative state changed within a confirmed tick"),
            "unexpected divergent full error: {error}"
        );
        check_unchanged(&client);

        // UpToDate whose state tick does not match the confirmed baseline.
        let up_to_date_mismatch = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 3,
                applied_tick: 4,
                state_tick: 4,
                update: SnapshotUpdate::UpToDate,
            },
            16,
            &key,
        );
        let error = client
            .accept_frame(
                &mut up_to_date_mismatch.as_slice(),
                up_to_date_mismatch.len(),
                &registry,
                8,
            )
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("prediction reply does not match the confirmed baseline"),
            "unexpected up-to-date baseline error: {error}"
        );
        check_unchanged(&client);

        // A valid higher-tick full reply recovers after all rejected frames.
        let tick4 = TickSnapshot::from_document(4, document(3.0)).unwrap();
        let recovery = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 3,
                applied_tick: 4,
                state_tick: 4,
                update: SnapshotUpdate::Full(Cow::Owned(tick4.clone())),
            },
            17,
            &key,
        );
        client
            .accept_frame(&mut recovery.as_slice(), recovery.len(), &registry, 8)
            .unwrap();
        assert_eq!(
            client.confirmed_state(),
            Some((tick4.tick, tick4.state_crc32c))
        );
        assert_eq!(client.applied_input(), (3, 4));
        assert_eq!(client.last_nonce(), Some(17));
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one test covers replay, wrong key, tampered tag/prefix/nonce, truncation, oversize and cross-family/cross-version frame rejection"
    )]
    #[test]
    fn authenticated_prediction_client_rejects_replay_wrong_key_tamper_and_bad_frames() {
        let key = ReplicationKey::from_bytes([0x33; 32]);
        let other = ReplicationKey::from_bytes([0x34; 32]);
        let server = history_server();
        let latest = TickSnapshot::from_document(3, document(2.0)).unwrap();
        let registry = ComponentRegistry::default();
        let mut client = AuthenticatedPredictionClient::new(key.clone());
        let full = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 100, &key);
        client
            .accept_frame(&mut full.as_slice(), full.len(), &registry, 8)
            .unwrap();
        let expected_state = Some((latest.tick, latest.state_crc32c));
        let check_unchanged = |client: &AuthenticatedPredictionClient| {
            assert_eq!(client.confirmed_state(), expected_state);
            assert_eq!(client.applied_input(), (1, 2));
            assert_eq!(client.last_nonce(), Some(100));
        };

        let error = client
            .accept_frame(&mut full.as_slice(), full.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "replayed nonce must fail: {error}"
        );
        check_unchanged(&client);

        let older_nonce =
            server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 99, &key);
        let error = client
            .accept_frame(&mut older_nonce.as_slice(), older_nonce.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "older validly signed nonce must be replay-rejected: {error}"
        );
        check_unchanged(&client);

        let wrong_key =
            server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 101, &other);
        let error = client
            .accept_frame(&mut wrong_key.as_slice(), wrong_key.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "wrong key must fail authentication: {error}"
        );
        check_unchanged(&client);

        let tag_offset =
            AUTHENTICATED_PREDICTION_HEADER.len() + PREDICTION_PREFIX_BYTES + NONCE_BYTES;
        let mut tampered_tag =
            server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 101, &key);
        tampered_tag[tag_offset] ^= 0x80;
        let error = client
            .accept_frame(
                &mut tampered_tag.as_slice(),
                tampered_tag.len(),
                &registry,
                8,
            )
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "tampered prediction tag must fail authentication: {error}"
        );
        check_unchanged(&client);

        let mut tampered_prefix =
            server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 102, &key);
        tampered_prefix[AUTHENTICATED_PREDICTION_HEADER.len()] ^= 0x01;
        let error = client
            .accept_frame(
                &mut tampered_prefix.as_slice(),
                tampered_prefix.len(),
                &registry,
                8,
            )
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "tampered ack prefix must fail authentication: {error}"
        );
        check_unchanged(&client);

        let mut tampered_nonce =
            server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 103, &key);
        tampered_nonce[AUTHENTICATED_PREDICTION_HEADER.len() + PREDICTION_PREFIX_BYTES] ^= 0x01;
        let error = client
            .accept_frame(
                &mut tampered_nonce.as_slice(),
                tampered_nonce.len(),
                &registry,
                8,
            )
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "tampered nonce must fail authentication: {error}"
        );
        check_unchanged(&client);

        let valid = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 104, &key);
        let mut truncated = &valid[..valid.len() - 1];
        let error = client
            .accept_frame(&mut truncated, valid.len(), &registry, 8)
            .unwrap_err();
        assert!(error.to_string().contains("I/O") || error.to_string().contains("length"));
        check_unchanged(&client);

        let mut reader = valid.as_slice();
        let error = client
            .accept_frame(&mut reader, valid.len() - 1, &registry, 8)
            .unwrap_err();
        assert!(error.to_string().contains("length"));
        check_unchanged(&client);

        // A snapshot-family authenticated frame is not a prediction frame.
        let snapshot_reply = server
            .reply_authenticated(SnapshotBaseline::Full, 105, &key)
            .unwrap();
        let mut snapshot_bytes = Vec::new();
        snapshot_reply
            .write_frame(&mut snapshot_bytes, 1024 * 1024)
            .unwrap();
        let error = client
            .accept_frame(
                &mut snapshot_bytes.as_slice(),
                snapshot_bytes.len(),
                &registry,
                8,
            )
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("unexpected authenticated record header"),
            "cross-family snapshot frame must fail decoding: {error}"
        );
        check_unchanged(&client);

        // A legacy unkeyed prediction frame is rejected by the keyed reader.
        let legacy = {
            let update = server.reply(SnapshotBaseline::Full).unwrap();
            let mut bytes = Vec::new();
            PredictionUpdate {
                applied_sequence: 1,
                applied_tick: 2,
                state_tick: 3,
                update,
            }
            .write_frame(&mut bytes, 1024 * 1024)
            .unwrap();
            bytes
        };
        let error = client
            .accept_frame(&mut legacy.as_slice(), legacy.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("unexpected authenticated record header"),
            "legacy frame must fail keyed decoding: {error}"
        );
        check_unchanged(&client);

        // A decoded reply whose nonce was altered after framing fails tag verification.
        let mut decoded = decode_authenticated_prediction(&server_prediction_frame(
            &server,
            SnapshotBaseline::Full,
            (1, 2),
            3,
            106,
            &key,
        ));
        decoded.reply.nonce = 107;
        let error = client.accept_prediction(decoded, &registry, 8).unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "mutated decoded nonce must fail authentication: {error}"
        );
        check_unchanged(&client);
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one test covers reset, reconnect, persistent watermark reload across sessions, replay rejection and corrupt/wrong-key watermark files"
    )]
    #[test]
    fn authenticated_prediction_client_reset_and_persistent_watermark_across_sessions() {
        let dir = temp_watermark_dir("auth-prediction");
        let path = dir.join("auth.watermark");
        let key = ReplicationKey::from_bytes([0x35; 32]);
        let other = ReplicationKey::from_bytes([0x36; 32]);
        let registry = ComponentRegistry::default();
        let mut server = ReplicationServer::new(8, 1024 * 1024);
        for (tick, x) in [(1, 0.0), (2, 1.0), (3, 2.0), (4, 3.0), (5, 4.0)] {
            server
                .publish(TickSnapshot::from_document(tick, document(x)).unwrap())
                .unwrap();
        }
        let mut first =
            AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &path).unwrap();
        assert_eq!(first.last_nonce(), None);
        assert_eq!(first.persistent_last(), None);
        assert_eq!(first.baseline(), SnapshotBaseline::Full);

        let tick3 = TickSnapshot::from_document(3, document(2.0)).unwrap();
        let full3 = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 1,
                applied_tick: 3,
                state_tick: 3,
                update: SnapshotUpdate::Full(Cow::Owned(tick3.clone())),
            },
            100,
            &key,
        );
        first
            .accept_frame(&mut full3.as_slice(), full3.len(), &registry, 8)
            .unwrap();
        assert_eq!(
            first.confirmed_state(),
            Some((tick3.tick, tick3.state_crc32c))
        );
        assert_eq!(first.applied_input(), (1, 3));
        assert_eq!(first.last_nonce(), Some(100));
        assert_eq!(first.persistent_last(), Some(100));
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(100)
        );

        first.reset();
        assert_eq!(first.baseline(), SnapshotBaseline::Full);
        assert_eq!(first.confirmed_state(), None);
        assert_eq!(first.state_tick(), None);
        assert_eq!(first.applied_input(), (1, 3));
        assert_eq!(first.last_nonce(), Some(100));
        assert_eq!(first.persistent_last(), Some(100));
        assert!(
            first
                .replay_pending(&registry, 8, &[], 0, |_, ()| Ok(()))
                .is_err()
        );
        let error = first
            .accept_frame(&mut full3.as_slice(), full3.len(), &registry, 8)
            .unwrap_err();
        assert!(error.to_string().contains("replay"));
        assert_eq!(first.last_nonce(), Some(100));
        assert_eq!(first.persistent_last(), Some(100));
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(100)
        );

        // Reconnect with a full snapshot and higher nonce.
        let latest = TickSnapshot::from_document(5, document(4.0)).unwrap();
        let full5 = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 2,
                applied_tick: 5,
                state_tick: 5,
                update: server.reply(SnapshotBaseline::Full).unwrap(),
            },
            101,
            &key,
        );
        first
            .accept_frame(&mut full5.as_slice(), full5.len(), &registry, 8)
            .unwrap();
        assert_eq!(
            first.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(first.applied_input(), (2, 5));
        assert_eq!(first.last_nonce(), Some(101));
        assert_eq!(first.persistent_last(), Some(101));
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(101)
        );

        // A new process reloads the persistent watermark and rejects old frames.
        let mut second =
            AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &path).unwrap();
        assert_eq!(second.last_nonce(), Some(101));
        assert_eq!(second.persistent_last(), Some(101));
        assert_eq!(second.baseline(), SnapshotBaseline::Full);
        assert_eq!(second.confirmed_state(), None);
        assert_eq!(second.applied_input(), (0, 0));
        for (bytes, label) in [(&full3, "old tick-3"), (&full5, "previous tick-5")] {
            let error = second
                .accept_frame(&mut bytes.as_slice(), bytes.len(), &registry, 8)
                .unwrap_err();
            assert!(
                error.to_string().contains("replay"),
                "{label} frame must be replay-rejected in the new session: {error}"
            );
            assert_eq!(second.last_nonce(), Some(101));
            assert_eq!(second.persistent_last(), Some(101));
        }

        let tick6 = TickSnapshot::from_document(6, document(5.0)).unwrap();
        let full6 = authenticated_prediction_frame(
            &PredictionUpdate {
                applied_sequence: 3,
                applied_tick: 6,
                state_tick: 6,
                update: SnapshotUpdate::Full(Cow::Owned(tick6.clone())),
            },
            102,
            &key,
        );
        second
            .accept_frame(&mut full6.as_slice(), full6.len(), &registry, 8)
            .unwrap();
        assert_eq!(
            second.confirmed_state(),
            Some((tick6.tick, tick6.state_crc32c))
        );
        assert_eq!(second.applied_input(), (3, 6));
        assert_eq!(second.last_nonce(), Some(102));
        assert_eq!(second.persistent_last(), Some(102));
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(102)
        );

        let corrupt = dir.join("corrupt.watermark");
        std::fs::write(&corrupt, b"corrupt").unwrap();
        assert!(matches!(
            AuthenticatedPredictionClient::with_persistent_watermark(key, &corrupt),
            Err(WatermarkFileError::Invalid { .. })
        ));
        assert!(matches!(
            AuthenticatedPredictionClient::with_persistent_watermark(other, &path),
            Err(WatermarkFileError::Invalid { .. })
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn authenticated_prediction_client_synchronizes_over_stream() {
        let key = ReplicationKey::from_bytes([0x37; 32]);
        let server = history_server();
        let latest = TickSnapshot::from_document(3, document(2.0)).unwrap();
        let registry = ComponentRegistry::default();
        let mut client = AuthenticatedPredictionClient::new(key.clone());

        let full = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 10, &key);
        let mut stream = MemoryDuplex::with_reply(full);
        let expected_request = prediction_request_bytes(client.baseline());
        let scene = client
            .synchronize_authenticated(&mut stream, &registry, 8, 1024 * 1024)
            .unwrap()
            .expect("full scene");
        assert_eq!(stream.written, expected_request);
        assert_eq!(player_x(&scene), 2.0);
        assert_eq!(
            client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(client.applied_input(), (1, 2));
        assert_eq!(client.last_nonce(), Some(10));

        let up_to_date = server_prediction_frame(&server, client.baseline(), (2, 3), 3, 11, &key);
        let mut stream = MemoryDuplex::with_reply(up_to_date);
        let expected_request = prediction_request_bytes(client.baseline());
        let result = client
            .synchronize_authenticated(&mut stream, &registry, 8, 1024 * 1024)
            .unwrap();
        assert!(result.is_none());
        assert_eq!(stream.written, expected_request);
        assert_eq!(client.applied_input(), (2, 3));
        assert_eq!(client.last_nonce(), Some(11));

        // A tampered reply on the stream fails authentication without changing
        // confirmed state, acknowledgement or watermark.
        let mut tampered = server_prediction_frame(&server, client.baseline(), (2, 3), 3, 12, &key);
        let tag_offset =
            AUTHENTICATED_PREDICTION_HEADER.len() + PREDICTION_PREFIX_BYTES + NONCE_BYTES;
        tampered[tag_offset] ^= 0x80;
        let mut stream = MemoryDuplex::with_reply(tampered);
        let error = client
            .synchronize_authenticated(&mut stream, &registry, 8, 1024 * 1024)
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "tampered stream reply must fail authentication: {error}"
        );
        assert_eq!(
            client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(client.applied_input(), (2, 3));
        assert_eq!(client.last_nonce(), Some(11));

        // A truncated stream frame is rejected without state or watermark movement.
        let mut stream = MemoryDuplex::with_reply(vec![0x56, 0x58, 0x53, 0x52, 0x02]);
        let error = client
            .synchronize_authenticated(&mut stream, &registry, 8, 1024 * 1024)
            .unwrap_err();
        assert!(!error.to_string().is_empty());
        assert_eq!(
            client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(client.applied_input(), (2, 3));
        assert_eq!(client.last_nonce(), Some(11));
    }

    #[test]
    fn authenticated_prediction_client_persistent_write_failure_rolls_back() {
        let dir = temp_watermark_dir("auth-prediction-write-fail");
        let key = ReplicationKey::from_bytes([0x41; 32]);
        let server = history_server();
        let registry = ComponentRegistry::default();
        let latest = TickSnapshot::from_document(3, document(2.0)).unwrap();
        let frame = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 100, &key);

        // Missing parent directory: construction starts unwatermarked, but the
        // atomic persistent write fails. Nothing in-memory may advance.
        let missing_parent = dir.join("missing");
        let missing_path = missing_parent.join("auth.watermark");
        let mut client =
            AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &missing_path)
                .unwrap();
        assert_eq!(client.last_nonce(), None);
        assert_eq!(client.persistent_last(), None);
        let error = client
            .accept_frame(&mut frame.as_slice(), frame.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("could not be written"),
            "unexpected write error: {error}"
        );
        assert_eq!(client.confirmed_state(), None);
        assert_eq!(client.applied_input(), (0, 0));
        assert_eq!(client.last_nonce(), None);
        assert_eq!(client.persistent_last(), None);
        assert_eq!(client.baseline(), SnapshotBaseline::Full);
        assert!(!missing_parent.exists());
        assert!(
            client
                .replay_pending(&registry, 8, &[], 0, |_, ()| Ok(()))
                .is_err()
        );
        assert_eq!(persistent_last(&missing_path, &key), None);

        // After the parent exists, retrying the *same* nonce succeeds because the
        // failed attempt consumed nothing.
        std::fs::create_dir_all(&missing_parent).unwrap();
        client
            .accept_frame(&mut frame.as_slice(), frame.len(), &registry, 8)
            .unwrap()
            .expect("full scene after retry");
        assert_eq!(
            client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(client.applied_input(), (1, 2));
        assert_eq!(client.last_nonce(), Some(100));
        assert_eq!(client.persistent_last(), Some(100));
        assert_eq!(persistent_last(&missing_path, &key), Some(100));

        // Read-only directory (when permissions are enforced for this user).
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let readonly = dir.join("readonly");
            std::fs::create_dir_all(&readonly).unwrap();
            std::fs::set_permissions(&readonly, std::fs::Permissions::from_mode(0o555)).unwrap();
            let enforced = std::fs::write(readonly.join(".probe"), b"x").is_err();
            if enforced {
                let path = readonly.join("auth.watermark");
                let mut readonly_client =
                    AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &path)
                        .unwrap();
                let error = readonly_client
                    .accept_frame(&mut frame.as_slice(), frame.len(), &registry, 8)
                    .unwrap_err();
                assert!(
                    error.to_string().contains("could not be written"),
                    "unexpected read-only write error: {error}"
                );
                assert_eq!(readonly_client.confirmed_state(), None);
                assert_eq!(readonly_client.applied_input(), (0, 0));
                assert_eq!(readonly_client.last_nonce(), None);
                assert_eq!(readonly_client.persistent_last(), None);
                assert!(!path.exists());
                std::fs::set_permissions(&readonly, std::fs::Permissions::from_mode(0o755))
                    .unwrap();
                readonly_client
                    .accept_frame(&mut frame.as_slice(), frame.len(), &registry, 8)
                    .unwrap()
                    .expect("full scene after restoring write permission");
                assert_eq!(
                    readonly_client.confirmed_state(),
                    Some((latest.tick, latest.state_crc32c))
                );
                assert_eq!(readonly_client.last_nonce(), Some(100));
                assert_eq!(persistent_last(&path, &key), Some(100));
            } else {
                let _ = std::fs::remove_file(readonly.join(".probe"));
                std::fs::set_permissions(&readonly, std::fs::Permissions::from_mode(0o755))
                    .unwrap();
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn authenticated_prediction_client_persistent_race_and_corruption_roll_back() {
        let dir = temp_watermark_dir("auth-prediction-race");
        let path = dir.join("auth.watermark");
        let key = ReplicationKey::from_bytes([0x42; 32]);
        let server = history_server();
        let registry = ComponentRegistry::default();
        let latest = TickSnapshot::from_document(3, document(2.0)).unwrap();
        let mut client =
            AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &path).unwrap();

        // Another session advances the on-disk watermark above this frame's nonce.
        let mut concurrent = PersistentWatermark::load(&path, &key).unwrap();
        concurrent.accept(105).unwrap();
        assert_eq!(persistent_last(&path, &key), Some(105));
        let lower = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 100, &key);
        let error = client
            .accept_frame(&mut lower.as_slice(), lower.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "concurrent higher watermark must reject: {error}"
        );
        assert_eq!(client.confirmed_state(), None);
        assert_eq!(client.applied_input(), (0, 0));
        assert_eq!(client.last_nonce(), None);
        assert_eq!(client.persistent_last(), None);
        assert_eq!(persistent_last(&path, &key), Some(105));

        // A retry with a higher nonce than the concurrent high-water succeeds.
        let higher = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 106, &key);
        client
            .accept_frame(&mut higher.as_slice(), higher.len(), &registry, 8)
            .unwrap()
            .expect("higher nonce after concurrent race");
        assert_eq!(
            client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(client.applied_input(), (1, 2));
        assert_eq!(client.last_nonce(), Some(106));
        assert_eq!(client.persistent_last(), Some(106));
        assert_eq!(persistent_last(&path, &key), Some(106));

        // External corruption discovered when persistent.accept re-reads the file
        // must roll back the staged state and both watermarks.
        let corrupt_path = dir.join("corrupt.watermark");
        let mut corrupt_client =
            AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &corrupt_path)
                .unwrap();
        let frame = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 2), 3, 200, &key);
        std::fs::write(&corrupt_path, b"corrupt").unwrap();
        let error = corrupt_client
            .accept_frame(&mut frame.as_slice(), frame.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("watermark"),
            "unexpected corrupt watermark error: {error}"
        );
        assert_eq!(corrupt_client.confirmed_state(), None);
        assert_eq!(corrupt_client.applied_input(), (0, 0));
        assert_eq!(corrupt_client.last_nonce(), None);
        assert_eq!(corrupt_client.persistent_last(), None);
        assert_eq!(std::fs::read(&corrupt_path).unwrap(), b"corrupt");

        // Clearing the external corruption allows the same nonce to be retried.
        std::fs::remove_file(&corrupt_path).unwrap();
        corrupt_client
            .accept_frame(&mut frame.as_slice(), frame.len(), &registry, 8)
            .unwrap()
            .expect("full scene after corruption cleared");
        assert_eq!(
            corrupt_client.confirmed_state(),
            Some((latest.tick, latest.state_crc32c))
        );
        assert_eq!(corrupt_client.applied_input(), (1, 2));
        assert_eq!(corrupt_client.last_nonce(), Some(200));
        assert_eq!(corrupt_client.persistent_last(), Some(200));
        assert_eq!(persistent_last(&corrupt_path, &key), Some(200));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn authenticated_prediction_client_write_failure_preserves_committed_state() {
        let dir = temp_watermark_dir("auth-prediction-committed-write-fail");
        let parent = dir.join("watermark");
        let path = parent.join("auth.watermark");
        let key = ReplicationKey::from_bytes([0x43; 32]);
        let registry = ComponentRegistry::default();
        let mut server = history_server();
        let tick3 = TickSnapshot::from_document(3, document(2.0)).unwrap();
        let tick4 = TickSnapshot::from_document(4, document(3.0)).unwrap();
        std::fs::create_dir_all(&parent).unwrap();
        let mut client =
            AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &path).unwrap();
        let full3 = server_prediction_frame(&server, SnapshotBaseline::Full, (1, 3), 3, 100, &key);
        let scene = client
            .accept_frame(&mut full3.as_slice(), full3.len(), &registry, 8)
            .unwrap()
            .expect("full tick-3 scene");
        assert_eq!(
            client.confirmed_state(),
            Some((tick3.tick, tick3.state_crc32c))
        );
        assert_eq!(client.applied_input(), (1, 3));
        assert_eq!(client.last_nonce(), Some(100));
        assert_eq!(persistent_last(&path, &key), Some(100));
        let _ = scene;

        // A later reply fails to persist because its watermark directory disappears.
        server
            .publish(TickSnapshot::from_document(4, document(3.0)).unwrap())
            .unwrap();
        std::fs::remove_dir_all(&parent).unwrap();
        let full4 = server_prediction_frame(&server, SnapshotBaseline::Full, (2, 4), 4, 101, &key);
        let error = client
            .accept_frame(&mut full4.as_slice(), full4.len(), &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("could not be written"),
            "unexpected committed-state write error: {error}"
        );
        assert_eq!(
            client.confirmed_state(),
            Some((tick3.tick, tick3.state_crc32c))
        );
        assert_eq!(client.applied_input(), (1, 3));
        assert_eq!(client.last_nonce(), Some(100));
        assert_eq!(client.persistent_last(), Some(100));
        assert_eq!(
            client.baseline(),
            SnapshotBaseline::Confirmed {
                tick: tick3.tick,
                state_crc32c: tick3.state_crc32c,
            }
        );
        let predicted = client
            .replay_pending(&registry, 8, &[], 0, |_, ()| Ok(()))
            .expect("committed tick-3 baseline and history remain usable");
        let player = predicted
            .resolve(&ObjectId("player".into()))
            .expect("player object");
        assert_eq!(
            predicted
                .graph
                .local(player)
                .expect("player transform")
                .translation
                .x,
            2.0
        );
        assert!(!path.exists());

        // Restoring the directory lets the same failed reply be retried.
        std::fs::create_dir_all(&parent).unwrap();
        client
            .accept_frame(&mut full4.as_slice(), full4.len(), &registry, 8)
            .unwrap()
            .expect("full tick-4 scene after retry");
        assert_eq!(
            client.confirmed_state(),
            Some((tick4.tick, tick4.state_crc32c))
        );
        assert_eq!(client.applied_input(), (2, 4));
        assert_eq!(client.last_nonce(), Some(101));
        assert_eq!(client.persistent_last(), Some(101));
        assert_eq!(persistent_last(&path, &key), Some(101));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn set_sibling_lock_age(path: &Path, age: Duration) {
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open sibling lock for mtime update");
        file.set_modified(SystemTime::now() - age)
            .expect("set sibling lock mtime");
    }

    fn stale_lock_age() -> Duration {
        SIBLING_LOCK_STALE_AGE + Duration::from_secs(2)
    }

    fn near_stale_lock_age() -> Duration {
        SIBLING_LOCK_STALE_AGE
            .checked_sub(Duration::from_secs(10))
            .expect("stale threshold exceeds test margin")
    }

    fn stale_foreign_lock_bytes() -> Vec<u8> {
        encode_sibling_lock_token(&[0x5a; SIBLING_LOCK_TOKEN_BYTES], 999, 123).to_vec()
    }

    fn assert_no_lock_artifacts(dir: &Path) {
        let leftovers: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".lock") || name.contains(".stale."))
            .collect();
        assert!(
            leftovers.is_empty(),
            "sibling lock artifacts left: {leftovers:?}"
        );
    }

    #[test]
    fn stale_sibling_locks_are_reclaimed_for_watermark_and_server_nonce() {
        let dir = temp_watermark_dir("stale-recovery");
        let key = ReplicationKey::from_bytes([0x67; 32]);

        // Legacy empty, corrupt and valid-foreign locks older than the threshold
        // are all reclaimable for the persistent watermark.
        for (file_name, lock_content, nonce) in [
            ("stale-empty.watermark", Vec::new(), 7_u64),
            ("stale-corrupt.watermark", b"corrupt".to_vec(), 9_u64),
            (
                "stale-foreign.watermark",
                stale_foreign_lock_bytes(),
                11_u64,
            ),
        ] {
            let target = dir.join(file_name);
            let lock_path = sibling_lock_path(&target, "auth.watermark");
            std::fs::write(&lock_path, lock_content).unwrap();
            set_sibling_lock_age(&lock_path, stale_lock_age());
            let mut watermark = PersistentWatermark::load(&target, &key).unwrap();
            watermark.accept(nonce).unwrap();
            assert_eq!(watermark.last(), Some(nonce));
            assert_eq!(
                PersistentWatermark::load(&target, &key).unwrap().last(),
                Some(nonce)
            );
            assert!(!lock_path.exists(), "stale lock must be reclaimed");
        }

        // A stale non-regular directory entry is also reclaimable.
        #[cfg(unix)]
        {
            let dir_target = dir.join("stale-dir.watermark");
            let dir_lock = sibling_lock_path(&dir_target, "auth.watermark");
            std::fs::create_dir(&dir_lock).unwrap();
            let dir_file = std::fs::File::open(&dir_lock).unwrap();
            dir_file
                .set_modified(SystemTime::now() - stale_lock_age())
                .unwrap();
            let mut dir_watermark = PersistentWatermark::load(&dir_target, &key).unwrap();
            dir_watermark.accept(13).unwrap();
            assert_eq!(dir_watermark.last(), Some(13));
            assert!(!dir_lock.exists());
        }

        // A stale transient reclaim guard left by a crashed reclaimer is also
        // reclaimed instead of blocking recovery forever.
        let guard_target = dir.join("guard.watermark");
        let guard_lock = sibling_lock_path(&guard_target, "auth.watermark");
        let guard_path = reclaim_guard_path(&guard_lock);
        std::fs::write(&guard_path, stale_foreign_lock_bytes()).unwrap();
        set_sibling_lock_age(&guard_path, stale_lock_age());
        let guard = try_acquire_reclaim_guard(&guard_lock)
            .unwrap()
            .expect("stale reclaim guard must be reclaimed");
        assert_eq!(read_sibling_lock_token(&guard_path), Some(guard.token));
        drop(guard);
        assert!(!guard_path.exists());

        // Stale empty lock on the initial server-nonce reservation.
        let initial_path = dir.join("stale-initial.nonce");
        let initial_lock = sibling_lock_path(&initial_path, "auth.nonce");
        std::fs::write(&initial_lock, b"").unwrap();
        set_sibling_lock_age(&initial_lock, stale_lock_age());
        let mut counter = ServerNonceCounter::load_or_reserve(&initial_path, &key, 100, 4).unwrap();
        assert_eq!(
            counter.reserved_block(),
            ServerNonceBlock {
                base: 100,
                end: 104
            }
        );
        assert_eq!(counter.next_nonce().unwrap(), 100);
        assert!(!initial_lock.exists());

        // Stale foreign lock at server-nonce block rollover.
        let roll_path = dir.join("stale-roll.nonce");
        let mut roll_counter =
            ServerNonceCounter::load_or_reserve(&roll_path, &key, 100, 4).unwrap();
        for expected in 100..104 {
            assert_eq!(roll_counter.next_nonce().unwrap(), expected);
        }
        let roll_lock = sibling_lock_path(&roll_path, "auth.nonce");
        std::fs::write(&roll_lock, stale_foreign_lock_bytes()).unwrap();
        set_sibling_lock_age(&roll_lock, stale_lock_age());
        assert_eq!(roll_counter.next_nonce().unwrap(), 104);
        assert_eq!(
            roll_counter.reserved_block(),
            ServerNonceBlock {
                base: 104,
                end: 108
            }
        );
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&roll_path, &key).unwrap(),
            Some(ServerNonceBlock {
                base: 104,
                end: 108
            })
        );
        assert!(!roll_lock.exists());
        assert_no_lock_artifacts(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fresh_and_near_threshold_sibling_locks_are_not_stolen() {
        let dir = temp_watermark_dir("fresh-locks");
        let key = ReplicationKey::from_bytes([0x68; 32]);

        // A corrupt watermark lock just below the threshold stays Busy/Locked
        // and is left byte-for-byte intact.
        let target = dir.join("near.watermark");
        let lock_path = sibling_lock_path(&target, "auth.watermark");
        std::fs::write(&lock_path, b"corrupt").unwrap();
        set_sibling_lock_age(&lock_path, near_stale_lock_age());
        let mut watermark = PersistentWatermark::load(&target, &key).unwrap();
        let before = std::fs::read(&lock_path).unwrap();
        let error = watermark.accept(1).unwrap_err();
        assert!(
            matches!(error, WatermarkFileError::Locked { ref path } if path.as_path() == lock_path.as_path()),
            "unexpected error: {error}"
        );
        assert_eq!(watermark.last(), None);
        assert_eq!(std::fs::read(&lock_path).unwrap(), before);
        assert!(!target.exists());

        // Once the same corrupt lock ages past the threshold it is reclaimed.
        set_sibling_lock_age(&lock_path, stale_lock_age());
        watermark.accept(1).unwrap();
        assert_eq!(watermark.last(), Some(1));
        assert!(!lock_path.exists());

        // A fresh valid lock owned by a foreign token is never stolen.
        let foreign_path = dir.join("fresh-foreign.watermark");
        let foreign_lock = sibling_lock_path(&foreign_path, "auth.watermark");
        let foreign_bytes = stale_foreign_lock_bytes();
        std::fs::write(&foreign_lock, &foreign_bytes).unwrap();
        let mut foreign_watermark = PersistentWatermark::load(&foreign_path, &key).unwrap();
        let error = foreign_watermark.accept(2).unwrap_err();
        assert!(
            matches!(error, WatermarkFileError::Locked { .. }),
            "unexpected error: {error}"
        );
        assert_eq!(std::fs::read(&foreign_lock).unwrap(), foreign_bytes);
        assert!(!foreign_path.exists());
        std::fs::remove_file(&foreign_lock).unwrap();
        foreign_watermark.accept(2).unwrap();
        assert_eq!(foreign_watermark.last(), Some(2));

        // The same fresh/corrupt rule applies to server-nonce locks.
        let nonce_path = dir.join("near.nonce");
        let nonce_lock = sibling_lock_path(&nonce_path, "auth.nonce");
        std::fs::write(&nonce_lock, b"corrupt").unwrap();
        set_sibling_lock_age(&nonce_lock, near_stale_lock_age());
        let before = std::fs::read(&nonce_lock).unwrap();
        let error = ServerNonceCounter::load_or_reserve(&nonce_path, &key, 100, 4).unwrap_err();
        assert!(
            matches!(error, ServerNonceFileError::Locked { ref path } if path.as_path() == nonce_lock.as_path()),
            "unexpected error: {error}"
        );
        assert_eq!(std::fs::read(&nonce_lock).unwrap(), before);
        assert!(!nonce_path.exists());
        set_sibling_lock_age(&nonce_lock, stale_lock_age());
        let counter = ServerNonceCounter::load_or_reserve(&nonce_path, &key, 100, 4).unwrap();
        assert_eq!(
            counter.reserved_block(),
            ServerNonceBlock {
                base: 100,
                end: 104
            }
        );
        assert!(!nonce_lock.exists());
        assert_no_lock_artifacts(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_lock_recheck_rejects_refreshed_or_replaced_lock() {
        let dir = temp_watermark_dir("recheck");
        let target = dir.join("recheck.watermark");
        let lock_path = sibling_lock_path(&target, "auth.watermark");

        // Same token, but mtime refreshed before reclaim: do not steal.
        std::fs::write(&lock_path, stale_foreign_lock_bytes()).unwrap();
        set_sibling_lock_age(&lock_path, stale_lock_age());
        let observed = observe_sibling_lock(&lock_path).unwrap().unwrap();
        std::fs::write(&lock_path, stale_foreign_lock_bytes()).unwrap();
        assert!(!try_reclaim_stale_sibling_lock(&lock_path, &observed).unwrap());
        assert_eq!(
            read_sibling_lock_token(&lock_path),
            Some([0x5a; SIBLING_LOCK_TOKEN_BYTES])
        );

        // Token replaced by a fresh foreign lock before reclaim: do not steal.
        set_sibling_lock_age(&lock_path, stale_lock_age());
        let observed = observe_sibling_lock(&lock_path).unwrap().unwrap();
        let replacement = encode_sibling_lock_token(&[0x7b; SIBLING_LOCK_TOKEN_BYTES], 7, 77);
        std::fs::write(&lock_path, replacement).unwrap();
        assert!(!try_reclaim_stale_sibling_lock(&lock_path, &observed).unwrap());
        assert_eq!(read_sibling_lock_token(&lock_path), Some([0x7b; 16]));
        std::fs::remove_file(&lock_path).unwrap();
        assert_no_lock_artifacts(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn stale_lock_reclaim_permission_errors_map_to_write() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_watermark_dir("reclaim-errors");
        let key = ReplicationKey::from_bytes([0x69; 32]);

        let target = dir.join("blocked.watermark");
        let lock_path = sibling_lock_path(&target, "auth.watermark");
        std::fs::write(&lock_path, stale_foreign_lock_bytes()).unwrap();
        set_sibling_lock_age(&lock_path, stale_lock_age());
        let mut watermark = PersistentWatermark::load(&target, &key).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let enforced = std::fs::write(dir.join(".probe"), b"x").is_err();
        let error = if enforced {
            Some(watermark.accept(1).unwrap_err())
        } else {
            None
        };
        if !enforced {
            let _ = std::fs::remove_file(dir.join(".probe"));
        }
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        if let Some(error) = error {
            assert!(
                matches!(error, WatermarkFileError::Write { .. }),
                "unexpected error: {error}"
            );
            assert_eq!(watermark.last(), None);
            assert!(lock_path.exists());
            watermark.accept(1).unwrap();
            assert_eq!(watermark.last(), Some(1));
            assert!(!lock_path.exists());
        } else {
            std::fs::remove_file(&lock_path).unwrap();
        }

        let nonce_path = dir.join("blocked.nonce");
        let nonce_lock = sibling_lock_path(&nonce_path, "auth.nonce");
        std::fs::write(&nonce_lock, b"").unwrap();
        set_sibling_lock_age(&nonce_lock, stale_lock_age());
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        let enforced = std::fs::write(dir.join(".probe"), b"x").is_err();
        let error = if enforced {
            Some(ServerNonceCounter::load_or_reserve(&nonce_path, &key, 100, 4).unwrap_err())
        } else {
            None
        };
        if !enforced {
            let _ = std::fs::remove_file(dir.join(".probe"));
        }
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        if let Some(error) = error {
            assert!(
                matches!(error, ServerNonceFileError::Write { .. }),
                "unexpected error: {error}"
            );
            assert!(nonce_lock.exists());
            assert!(!nonce_path.exists());
            let counter = ServerNonceCounter::load_or_reserve(&nonce_path, &key, 100, 4).unwrap();
            assert_eq!(
                counter.reserved_block(),
                ServerNonceBlock {
                    base: 100,
                    end: 104
                }
            );
            assert!(!nonce_lock.exists());
        } else {
            std::fs::remove_file(&nonce_lock).unwrap();
        }
        assert_no_lock_artifacts(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sibling_lock_drop_removes_only_its_own_token() {
        let dir = temp_watermark_dir("token-ownership");
        let target = dir.join("owned.watermark");
        let lock_path = sibling_lock_path(&target, "auth.watermark");

        // Replacing the lock with another token must survive the old owner's drop.
        let lock = acquire_sibling_lock(&target, "auth.watermark").unwrap();
        let first_token = lock.token;
        assert_eq!(read_sibling_lock_token(&lock_path), Some(lock.token));
        let bytes = std::fs::read(&lock_path).unwrap();
        assert_eq!(bytes.len(), SIBLING_LOCK_FILE_BYTES);
        assert_eq!(&bytes[..5], &SIBLING_LOCK_MAGIC);
        assert_eq!(
            u32::from_be_bytes(bytes[21..25].try_into().unwrap()),
            std::process::id()
        );
        let foreign = encode_sibling_lock_token(&[0x33; SIBLING_LOCK_TOKEN_BYTES], 4242, 77);
        std::fs::write(&lock_path, foreign).unwrap();
        drop(lock);
        assert_eq!(std::fs::read(&lock_path).unwrap(), foreign);
        std::fs::remove_file(&lock_path).unwrap();

        // A corrupt/replaced lock is also left alone.
        let lock = acquire_sibling_lock(&target, "auth.watermark").unwrap();
        assert_ne!(lock.token, first_token, "owner tokens must be unique");
        std::fs::write(&lock_path, b"corrupt").unwrap();
        drop(lock);
        assert_eq!(std::fs::read(&lock_path).unwrap(), b"corrupt");
        std::fs::remove_file(&lock_path).unwrap();

        // Normal release removes its own token lock.
        let lock = acquire_sibling_lock(&target, "auth.watermark").unwrap();
        assert!(lock_path.exists());
        drop(lock);
        assert!(!lock_path.exists());
        assert_no_lock_artifacts(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn racing_stale_lock_reclaim_has_a_single_winner() {
        use std::sync::{Arc, Barrier, mpsc};

        let dir = temp_watermark_dir("reclaim-race");
        let target = dir.join("raced.watermark");
        let lock_path = sibling_lock_path(&target, "auth.watermark");
        std::fs::write(&lock_path, stale_foreign_lock_bytes()).unwrap();
        set_sibling_lock_age(&lock_path, stale_lock_age());

        let barrier = Arc::new(Barrier::new(3));
        let (result_tx, result_rx) = mpsc::channel::<(usize, Result<(), String>)>();
        let mut release_txs = Vec::new();
        let mut handles = Vec::new();
        for id in 0..2 {
            let (release_tx, release_rx) = mpsc::channel::<()>();
            release_txs.push(release_tx);
            let target = target.clone();
            let lock_path = lock_path.clone();
            let barrier = Arc::clone(&barrier);
            let result_tx = result_tx.clone();
            handles.push(std::thread::spawn(move || {
                barrier.wait();
                match acquire_sibling_lock(&target, "auth.watermark") {
                    Ok(lock) => {
                        result_tx.send((id, Ok(()))).unwrap();
                        let _ = release_rx.recv_timeout(Duration::from_secs(5));
                        assert_eq!(
                            read_sibling_lock_token(&lock_path),
                            Some(lock.token),
                            "winner lock must still carry its own token"
                        );
                        drop(lock);
                    }
                    Err(SiblingLockError::Busy(path)) => {
                        assert_eq!(path, lock_path);
                        let _ = result_tx.send((id, Err("busy".into())));
                    }
                    Err(SiblingLockError::Io(error)) => {
                        let _ = result_tx.send((id, Err(format!("io: {error}"))));
                    }
                }
            }));
        }
        drop(result_tx);
        barrier.wait();
        let first = result_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("first contender result");
        let second = result_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("second contender result");
        for release_tx in release_txs {
            let _ = release_tx.send(());
        }
        for handle in handles {
            handle.join().expect("contender thread joined");
        }
        let results = [first, second];
        let winners = results.iter().filter(|(_, result)| result.is_ok()).count();
        let losers = results
            .iter()
            .filter(|(_, result)| matches!(result, Err(message) if message == "busy"))
            .count();
        assert_eq!(winners, 1, "exactly one reclaimer must win: {results:?}");
        assert_eq!(
            losers, 1,
            "the other contender must observe Busy: {results:?}"
        );
        assert!(!lock_path.exists(), "winner release must remove its lock");
        assert_no_lock_artifacts(&dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod recovery;

#[cfg(test)]
mod scoped_record_tests {
    use super::*;
    use crate::{
        SCOPED_AUTHENTICATED_APPLIED_INPUT_HEADER, SCOPED_AUTHENTICATED_CHARACTER_HEADER,
        SCOPED_AUTHENTICATED_CHECKPOINT_HEADER, SCOPED_AUTHENTICATED_INPUT_ACK_HEADER,
        SCOPED_AUTHENTICATED_UNSEQUENCED_INPUT_ACK_HEADER, SCOPED_RECORD_SCOPE_BYTES,
        ScopedCommandRequest, ScopedRecord, read_scoped_record, verify_scoped_record,
        write_scoped_record,
    };

    fn key() -> ReplicationKey {
        ReplicationKey::from_bytes([0x66; 32])
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table-driven test covers every scoped record family and scope/tamper rule"
    )]
    fn scoped_record_helpers_cover_all_families_and_reject_scope_tamper() {
        let key = key();
        let other = ReplicationKey::from_bytes([0x67; 32]);
        let families: [(AuthenticatedRecordKind, [u8; 5], &[u8]); 5] = [
            (
                AuthenticatedRecordKind::ScopedCharacter,
                SCOPED_AUTHENTICATED_CHARACTER_HEADER,
                b"character-payload" as &[u8],
            ),
            (
                AuthenticatedRecordKind::ScopedCheckpoint,
                SCOPED_AUTHENTICATED_CHECKPOINT_HEADER,
                b"checkpoint-payload" as &[u8],
            ),
            (
                AuthenticatedRecordKind::ScopedInputAck,
                SCOPED_AUTHENTICATED_INPUT_ACK_HEADER,
                b"" as &[u8],
            ),
            (
                AuthenticatedRecordKind::ScopedAppliedInput,
                SCOPED_AUTHENTICATED_APPLIED_INPUT_HEADER,
                b"" as &[u8],
            ),
            (
                AuthenticatedRecordKind::ScopedUnsequencedInputAck,
                SCOPED_AUTHENTICATED_UNSEQUENCED_INPUT_ACK_HEADER,
                b"" as &[u8],
            ),
        ];
        for (kind, header, payload) in families {
            let family_len = kind.prefix_len() - SCOPED_RECORD_SCOPE_BYTES;
            let family: Vec<u8> = (0..family_len).map(|i| i as u8 + 0x30).collect();
            let mut bytes = Vec::new();
            write_scoped_record(
                &mut bytes,
                ScopedRecord {
                    kind,
                    session_id: 42,
                    epoch: 7,
                    family_prefix: &family,
                    payload,
                },
                100,
                &key,
                4096,
            )
            .unwrap();
            assert_eq!(&bytes[..5], &header, "{kind:?} header");
            assert_eq!(
                bytes.len(),
                authenticated_record_overhead(kind.prefix_len()) + payload.len(),
                "{kind:?} length"
            );
            assert_eq!(&bytes[5..13], &42u64.to_be_bytes());
            assert_eq!(&bytes[13..21], &7u64.to_be_bytes());
            assert_eq!(&bytes[21..21 + family_len], family.as_slice());
            let mut reader = bytes.as_slice();
            let (epoch, record) =
                read_scoped_record(&mut reader, kind, 42, &key, bytes.len()).unwrap();
            assert_eq!(epoch, 7);
            assert_eq!(record.nonce, 100);
            assert_eq!(record.prefix, scoped_record_prefix(42, 7, &family));
            assert_eq!(record.payload, payload);
            assert_eq!(verify_scoped_record(&key, kind, &record, 42).unwrap(), 7);
            assert!(
                verify_scoped_record(&key, kind, &record, 43)
                    .unwrap_err()
                    .to_string()
                    .contains("session mismatch")
            );
            assert!(
                verify_scoped_record(&other, kind, &record, 42)
                    .unwrap_err()
                    .to_string()
                    .contains("authentication")
            );

            // Every scope/family/nonce/tag/payload byte is authenticated or checked.
            let tag_offset = 5 + kind.prefix_len() + 8;
            let payload_offset = authenticated_record_overhead(kind.prefix_len());
            for offset in [5, 13, 21, 5 + kind.prefix_len(), tag_offset, payload_offset] {
                if offset == payload_offset && payload.is_empty() {
                    continue;
                }
                let mut tampered = bytes.clone();
                tampered[offset] ^= 0x01;
                let mut reader = tampered.as_slice();
                let result = read_scoped_record(&mut reader, kind, 42, &key, tampered.len());
                assert!(result.is_err(), "{kind:?} tamper at {offset} accepted");
            }

            // Legacy vs scoped kinds are mutually exclusive.
            let mut reader = bytes.as_slice();
            assert!(
                read_scoped_record(
                    &mut reader,
                    AuthenticatedRecordKind::Character,
                    42,
                    &key,
                    bytes.len()
                )
                .is_err()
            );
            let mut legacy = Vec::new();
            write_authenticated_record(
                &mut legacy,
                AuthenticatedRecordKind::Character,
                &[0u8; 16],
                1,
                b"legacy",
                &key,
                4096,
            )
            .unwrap();
            let mut reader = legacy.as_slice();
            assert!(
                read_scoped_record(
                    &mut reader,
                    AuthenticatedRecordKind::ScopedCharacter,
                    42,
                    &key,
                    legacy.len()
                )
                .is_err()
            );
            assert!(
                verify_scoped_record(
                    &key,
                    AuthenticatedRecordKind::ScopedCharacter,
                    &AuthenticatedRecord {
                        nonce: 1,
                        prefix: vec![0; AuthenticatedRecordKind::ScopedCharacter.prefix_len()],
                        tag: [0; 32],
                        payload: b"legacy".to_vec(),
                    },
                    42,
                )
                .is_err()
            );
            // Non-scoped kinds are rejected explicitly by both helpers.
            let mut reader = legacy.as_slice();
            assert!(
                read_scoped_record(
                    &mut reader,
                    AuthenticatedRecordKind::Character,
                    42,
                    &key,
                    legacy.len()
                )
                .is_err()
            );
            let mut rejected = Vec::new();
            assert!(
                write_scoped_record(
                    &mut rejected,
                    ScopedRecord {
                        kind: AuthenticatedRecordKind::Character,
                        session_id: 42,
                        epoch: 7,
                        family_prefix: &[0u8; 16],
                        payload: b"x",
                    },
                    1,
                    &key,
                    4096,
                )
                .is_err()
            );
            assert!(rejected.is_empty());

            // Zero scope, wrong family prefix length and payload rules fail.
            let mut rejected = Vec::new();
            for (session_id, epoch, family_prefix) in [
                (0, 7, family.as_slice()),
                (42, 0, family.as_slice()),
                (42, 7, &[0u8; 1][..]),
            ] {
                assert!(
                    write_scoped_record(
                        &mut rejected,
                        ScopedRecord {
                            kind,
                            session_id,
                            epoch,
                            family_prefix,
                            payload,
                        },
                        1,
                        &key,
                        4096,
                    )
                    .is_err()
                );
            }
            assert!(rejected.is_empty());
            if kind.requires_empty_payload() {
                let mut rejected = Vec::new();
                assert!(
                    write_scoped_record(
                        &mut rejected,
                        ScopedRecord {
                            kind,
                            session_id: 42,
                            epoch: 7,
                            family_prefix: &family,
                            payload: b"non-empty",
                        },
                        1,
                        &key,
                        4096,
                    )
                    .is_err()
                );
                assert!(rejected.is_empty());
            }
        }
    }

    #[test]
    fn scoped_command_request_scope_roundtrips_and_validates() {
        assert!(ScopedCommandRequest::new(0, 0).is_err());
        assert!(ScopedCommandRequest::new(0, 7).is_err());
        // Epoch 0 means unknown/first contact and is accepted by the
        // constructor and wire format; servers reply with their current epoch.
        let first_contact = ScopedCommandRequest::new(42, 0).unwrap();
        assert_eq!((first_contact.session_id, first_contact.epoch), (42, 0));
        let mut first_bytes = Vec::new();
        first_contact.write(&mut first_bytes).unwrap();
        assert_eq!(&first_bytes[..8], &42u64.to_be_bytes());
        assert_eq!(&first_bytes[8..], &0u64.to_be_bytes());
        assert_eq!(
            ScopedCommandRequest::read(&mut first_bytes.as_slice()).unwrap(),
            first_contact
        );
        let request = ScopedCommandRequest::new(42, 7).unwrap();
        let mut bytes = Vec::new();
        request.write(&mut bytes).unwrap();
        assert_eq!(bytes.len(), SCOPED_RECORD_SCOPE_BYTES);
        assert_eq!(&bytes[..8], &42u64.to_be_bytes());
        assert_eq!(&bytes[8..], &7u64.to_be_bytes());
        let decoded = ScopedCommandRequest::read(&mut bytes.as_slice()).unwrap();
        assert_eq!(decoded, request);
        assert!(ScopedCommandRequest::read(&mut [0u8; 8].as_slice()).is_err());
    }
}
