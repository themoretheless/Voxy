//! Durable state hardening for authenticated replication.
//!
//! Keyed nonce, replay-watermark and client-epoch files are paired with a
//! sibling `.anchor` companion carrying a monotonically increasing generation
//! and a keyed BLAKE3 tag over the exact primary bytes. A missing companion or
//! primary, a tampered pair, a torn write (one file updated, the other not) and
//! a *primary-only* rollback (primary restored while the newer companion stays)
//! fail closed instead of silently accepting stale state.
//!
//! Two limits are inherent without an external monotonic anchor (such as a
//! trusted remote high-water or hardware counter), and are **not** detected:
//! restoring **both** primary and companion to an older internally consistent
//! authentic pair (**full-pair rollback**), and deleting *all* trusted state
//! files (primary, companion and the key itself when unkeyed). An attacker with
//! rollback control over both files can replay older accepted nonces/epochs;
//! deleting everything is indistinguishable from a fresh client/server. See
//! the rollback-regression tests in this module and in
//! `tests/replication_auth_multiprocess.rs`.
//!
//! Updates hold the same owner-token sibling lock protocol as
//! [`crate::PersistentWatermark`] and [`crate::ServerNonceCounter`]; the client
//! epoch update uses it too so concurrent processes converge on the highest
//! accepted epoch. Because companion and primary are separate atomic renames,
//! unlocked readers may briefly observe a torn pair; load paths boundedly retry
//! only those transient pair-inconsistency errors (up to
//! [`TRANSIENT_READ_ATTEMPTS`] with [`TRANSIENT_READ_RETRY_DELAY`]) and still
//! fail closed on a persistent mismatch.

use crate::DocumentError;
use crate::replication::AuthenticatedPredictionClient;
use crate::replication::SiblingLockError;
use crate::replication_session::ScopedRequest;
use crate::replication_session_auth::{
    PersistentWatermark, ReplicationKey, ServerNonceBlock, ServerNonceFileError,
    WatermarkFileError, acquire_sibling_lock, read_server_nonce_block, read_watermark_file,
};
use std::io::{self, Read as _, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// Companion suffix appended to a durable state file name.
pub const STATE_ANCHOR_SUFFIX: &str = ".anchor";
/// Magic bytes of a durable state companion file.
pub const STATE_ANCHOR_MAGIC: [u8; 5] = *b"VXAN\x01";
/// Exact companion length: magic (5) + generation (8 BE) + keyed tag (32).
pub const STATE_ANCHOR_BYTES: usize = 45;
/// Keyed-tag domain for companion files.
pub const STATE_ANCHOR_TAG_DOMAIN: &[u8] = b"voxy.replication.state-anchor.v1";
/// Primary client epoch file magic (kept compatible with earlier rounds).
pub const CLIENT_EPOCH_MAGIC: &[u8] = b"VOXYEPOCH\x01";
/// Keyed-tag domain for the client epoch primary file.
pub const CLIENT_EPOCH_TAG_DOMAIN: &[u8] = b"voxy.replication.client-epoch.v1";
/// Keyed-tag domain for watermark companion files.
pub(crate) const WATERMARK_ANCHOR_DOMAIN: &[u8] = b"voxy.replication.client-watermark-anchor.v1";
/// Keyed-tag domain for server-nonce companion files.
pub(crate) const SERVER_NONCE_ANCHOR_DOMAIN: &[u8] = b"voxy.replication.server-nonce-anchor.v1";
/// Domain for deriving a TLS-client session token from its leaf certificate.
const IDENTITY_SESSION_DOMAIN: &[u8] = b"voxy.replication.identity-session.v1";
static ATOMIC_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
/// Upper bound for generic anchored primary reads (state files are tiny).
const MAX_ANCHORED_PRIMARY_BYTES: usize = 64 * 1024;
/// Bounded unlocked-read retries for transient companion/primary rename gaps.
pub(crate) const TRANSIENT_READ_ATTEMPTS: usize = 50;
/// Delay between transient reader retries.
pub(crate) const TRANSIENT_READ_RETRY_DELAY: Duration = Duration::from_millis(2);
const PAIR_ANCHOR_EXTRA: &str = "state anchor exists but state file is missing (deletion, primary-only rollback or concurrent update)";
const PAIR_ANCHOR_MISSING: &str =
    "state anchor is missing (deleted companion, rollback, concurrent update or legacy state)";
const PAIR_ANCHOR_MISMATCH: &str =
    "state anchor authentication failed (primary-only rollback, torn write, tamper or wrong key)";

#[derive(Debug, thiserror::Error)]
pub enum ClientEpochFileError {
    #[error("client epoch file {path} could not be read: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid client epoch file {path}: {reason}")]
    Invalid { path: PathBuf, reason: String },
    #[error("stale server epoch {epoch}; persisted client epoch is {stored}")]
    Stale { epoch: u64, stored: u64 },
    #[error("client epoch lock {path} stayed busy")]
    Locked { path: PathBuf },
    #[error("client epoch file {path} could not be written: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

#[derive(Debug)]
pub(crate) enum AnchorErrorKind {
    Invalid(&'static str),
    Read(io::Error),
    Write(io::Error),
}

#[derive(Debug)]
pub(crate) struct AnchorError {
    pub(crate) path: PathBuf,
    pub(crate) kind: AnchorErrorKind,
}

impl AnchorError {
    pub(crate) fn invalid(path: &Path, reason: &'static str) -> Self {
        Self {
            path: path.to_path_buf(),
            kind: AnchorErrorKind::Invalid(reason),
        }
    }

    pub(crate) fn read(path: &Path, source: io::Error) -> Self {
        Self {
            path: path.to_path_buf(),
            kind: AnchorErrorKind::Read(source),
        }
    }

    pub(crate) fn write(path: &Path, source: io::Error) -> Self {
        Self {
            path: path.to_path_buf(),
            kind: AnchorErrorKind::Write(source),
        }
    }
}

/// Returns the sibling companion path for a durable state file.
#[must_use]
pub fn state_anchor_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().map_or_else(
        || std::ffi::OsString::from("state"),
        std::ffi::OsStr::to_os_string,
    );
    name.push(STATE_ANCHOR_SUFFIX);
    path.with_file_name(name)
}

/// Derives a deterministic non-zero session token from a TLS client identity
/// (leaf certificate DER). Server and client compute the same token, giving
/// keyed TLS requests default session binding without a shared session env var.
#[must_use]
pub fn derive_session_id(identity: &[u8]) -> u64 {
    let mut hasher = blake3::Hasher::new();
    hasher.update(IDENTITY_SESSION_DOMAIN);
    hasher.update(identity);
    let bytes = hasher.finalize();
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&bytes.as_bytes()[..8]);
    let id = u64::from_be_bytes(raw);
    if id == 0 { 1 } else { id }
}

fn anchor_tag(
    key: Option<&ReplicationKey>,
    domain: &[u8],
    generation: u64,
    primary: &[u8],
) -> [u8; 32] {
    match key {
        Some(key) => key.scoped_record_tag(domain, generation, &STATE_ANCHOR_MAGIC, primary),
        None => {
            let mut hasher = blake3::Hasher::new();
            hasher.update(domain);
            hasher.update(&generation.to_le_bytes());
            hasher.update(&STATE_ANCHOR_MAGIC);
            hasher.update(primary);
            *hasher.finalize().as_bytes()
        }
    }
}

fn tags_equal(left: &[u8; 32], right: &[u8; 32]) -> bool {
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

fn encode_anchor(
    key: Option<&ReplicationKey>,
    domain: &[u8],
    generation: u64,
    primary: &[u8],
) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(STATE_ANCHOR_BYTES);
    bytes.extend_from_slice(&STATE_ANCHOR_MAGIC);
    bytes.extend_from_slice(&generation.to_be_bytes());
    bytes.extend_from_slice(&anchor_tag(key, domain, generation, primary));
    bytes
}

fn parse_anchor(
    path: &Path,
    key: Option<&ReplicationKey>,
    domain: &[u8],
    primary: &[u8],
    bytes: &[u8],
) -> Result<u64, AnchorError> {
    if bytes.len() != STATE_ANCHOR_BYTES {
        return Err(AnchorError::invalid(path, "invalid state anchor length"));
    }
    if bytes[..STATE_ANCHOR_MAGIC.len()] != STATE_ANCHOR_MAGIC {
        return Err(AnchorError::invalid(
            path,
            "unknown state anchor format version",
        ));
    }
    let generation_bytes: [u8; 8] = bytes[5..13]
        .try_into()
        .map_err(|_| AnchorError::invalid(path, "invalid state anchor generation"))?;
    let generation = u64::from_be_bytes(generation_bytes);
    if generation == 0 {
        return Err(AnchorError::invalid(
            path,
            "state anchor generation must be non-zero",
        ));
    }
    let tag: [u8; 32] = bytes[13..]
        .try_into()
        .map_err(|_| AnchorError::invalid(path, "invalid state anchor tag"))?;
    if !tags_equal(&anchor_tag(key, domain, generation, primary), &tag) {
        return Err(AnchorError::invalid(path, PAIR_ANCHOR_MISMATCH));
    }
    Ok(generation)
}

fn read_limited(path: &Path, maximum: usize) -> Result<Option<Vec<u8>>, io::Error> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut limited = file.take((maximum as u64).saturating_add(1));
    let mut bytes = Vec::new();
    limited.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// Validates the primary/companion pair (`primary == None` for a missing
/// primary) and returns its generation (`0` when both files are absent).
pub(crate) fn validate_pair(
    path: &Path,
    key: Option<&ReplicationKey>,
    domain: &[u8],
    primary: Option<&[u8]>,
) -> Result<u64, AnchorError> {
    let anchor_path = state_anchor_path(path);
    let anchor = read_limited(&anchor_path, STATE_ANCHOR_BYTES)
        .map_err(|source| AnchorError::read(&anchor_path, source))?;
    match (primary, anchor) {
        (None, None) => Ok(0),
        (None, Some(_)) => Err(AnchorError::invalid(path, PAIR_ANCHOR_EXTRA)),
        (Some(_), None) => Err(AnchorError::invalid(path, PAIR_ANCHOR_MISSING)),
        (Some(primary), Some(anchor)) => parse_anchor(path, key, domain, primary, &anchor),
    }
}

/// Whether an anchor failure reason can be a transient torn-pair observation
/// during a concurrent two-rename update. Real corruption/tamper reasons are
/// not retried.
pub(crate) fn is_transient_anchor_reason(reason: &str) -> bool {
    reason == PAIR_ANCHOR_EXTRA || reason == PAIR_ANCHOR_MISSING || reason == PAIR_ANCHOR_MISMATCH
}

/// Runs an unlocked durable-state read with bounded retries while `retryable`
/// reports a transient torn-pair observation. Persistent mismatches return
/// their error after the bound; non-transient errors return immediately.
pub(crate) fn read_with_retry<T, E>(
    mut read: impl FnMut() -> Result<T, E>,
    retryable: impl Fn(&E) -> bool,
) -> Result<T, E> {
    let mut attempt = 0_usize;
    loop {
        match read() {
            Ok(value) => return Ok(value),
            Err(error) => {
                attempt += 1;
                if attempt >= TRANSIENT_READ_ATTEMPTS || !retryable(&error) {
                    return Err(error);
                }
                std::thread::sleep(TRANSIENT_READ_RETRY_DELAY);
            }
        }
    }
}

/// Reads a primary file with its companion, validating the pair. Returns
/// `(primary_bytes, generation)` or `None` when both files are absent.
pub(crate) fn read_anchored_pair(
    path: &Path,
    key: Option<&ReplicationKey>,
    domain: &[u8],
) -> Result<Option<(Vec<u8>, u64)>, AnchorError> {
    let primary = read_limited(path, MAX_ANCHORED_PRIMARY_BYTES)
        .map_err(|source| AnchorError::read(path, source))?;
    if primary
        .as_ref()
        .is_some_and(|bytes| bytes.len() > MAX_ANCHORED_PRIMARY_BYTES)
    {
        return Err(AnchorError::invalid(
            path,
            "anchored state file is oversized",
        ));
    }
    let generation = validate_pair(path, key, domain, primary.as_deref())?;
    Ok(primary.map(|bytes| (bytes, generation)))
}

/// Unlocked anchored watermark load with bounded transient torn-pair retries.
pub(crate) fn load_watermark_with_retry(
    path: &Path,
    key: &ReplicationKey,
) -> Result<Option<u64>, WatermarkFileError> {
    read_with_retry(
        || read_watermark_file(path, key),
        |error| {
            matches!(
                error,
                WatermarkFileError::Invalid { reason, .. } if is_transient_anchor_reason(reason)
            )
        },
    )
}

/// Unlocked anchored server-nonce block read with bounded torn-pair retries.
pub(crate) fn read_nonce_block_with_retry(
    path: &Path,
    key: &ReplicationKey,
) -> Result<Option<ServerNonceBlock>, ServerNonceFileError> {
    read_with_retry(
        || read_server_nonce_block(path, key),
        |error| {
            matches!(
                error,
                ServerNonceFileError::Invalid { reason, .. }
                    if is_transient_anchor_reason(reason)
            )
        },
    )
}

/// Unlocked load variant of [`read_anchored_pair`] that bounded-retries the
/// transient torn-pair observations possible between the two atomic renames.
fn read_anchored_pair_retry(
    path: &Path,
    key: Option<&ReplicationKey>,
    domain: &[u8],
) -> Result<Option<(Vec<u8>, u64)>, AnchorError> {
    read_with_retry(
        || read_anchored_pair(path, key, domain),
        |error| {
            matches!(
                &error.kind,
                AnchorErrorKind::Invalid(reason) if is_transient_anchor_reason(reason)
            )
        },
    )
}

/// Writes a primary file and its next-generation companion. The caller must
/// hold the sibling lock for `path`. A crash between the two renames leaves a
/// mismatched pair that fails closed on the next load (detected crash litter).
/// Restoring both files later to an older consistent pair is the documented
/// full-pair rollback limit and cannot be detected here.
pub(crate) fn write_anchored_primary(
    path: &Path,
    key: Option<&ReplicationKey>,
    domain: &[u8],
    primary: &[u8],
) -> Result<u64, AnchorError> {
    let generation = read_anchored_pair(path, key, domain)?
        .map_or(0, |(_, generation)| generation)
        .checked_add(1)
        .ok_or_else(|| AnchorError::invalid(path, "state anchor generation exhausted"))?;
    // Write the companion first: an anchor write failure leaves the primary
    // untouched, while a primary write failure after the anchor leaves a torn
    // pair that fails closed on the next load (detected crash litter).
    let anchor = encode_anchor(key, domain, generation, primary);
    write_atomic_sibling(&state_anchor_path(path), &anchor)
        .map_err(|source| AnchorError::write(&state_anchor_path(path), source))?;
    write_atomic_sibling(path, primary).map_err(|source| AnchorError::write(path, source))?;
    Ok(generation)
}

pub(crate) fn write_atomic_sibling(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent"))?;
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
    let mut temp = None;
    let mut handle = None;
    for _ in 0..16 {
        let counter = ATOMIC_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut name = std::ffi::OsString::from(".");
        name.push(file_name);
        name.push(format!(".{}.{}.tmp", std::process::id(), counter));
        let candidate = parent.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp = Some(candidate);
                handle = Some(file);
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(source) => return Err(source),
        }
    }
    // Scope the file handle so it is closed before rename on every target
    // (explicit `drop(file)` is a no-op on wasm where the stub handle has no
    // destructor and is rejected by clippy::drop_non_drop).
    let (temp, result) = {
        let (Some(temp), Some(mut file)) = (temp, handle) else {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "could not create a unique temporary file",
            ));
        };
        let result = file.write_all(bytes).and_then(|()| file.sync_all());
        (temp, result)
    };
    if let Err(source) = result {
        let _ = std::fs::remove_file(&temp);
        return Err(source);
    }
    if let Err(source) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(source);
    }
    Ok(())
}

fn map_epoch_anchor_error(_path: &Path, error: AnchorError) -> ClientEpochFileError {
    match error.kind {
        AnchorErrorKind::Invalid(reason) => ClientEpochFileError::Invalid {
            path: error.path,
            reason: reason.into(),
        },
        AnchorErrorKind::Read(source) => ClientEpochFileError::Read {
            path: error.path,
            source,
        },
        AnchorErrorKind::Write(source) => ClientEpochFileError::Write {
            path: error.path,
            source,
        },
    }
}

fn map_epoch_lock_error(path: &Path, error: SiblingLockError) -> ClientEpochFileError {
    match error {
        SiblingLockError::Busy(lock_path) => ClientEpochFileError::Locked { path: lock_path },
        SiblingLockError::Io(source) => ClientEpochFileError::Write {
            path: path.to_path_buf(),
            source,
        },
    }
}

fn parse_epoch_primary(
    path: &Path,
    bytes: &[u8],
    key: Option<&ReplicationKey>,
) -> Result<u64, ClientEpochFileError> {
    let Some(body) = bytes.strip_prefix(CLIENT_EPOCH_MAGIC) else {
        return Err(ClientEpochFileError::Invalid {
            path: path.to_path_buf(),
            reason: "invalid client epoch file magic".into(),
        });
    };
    let expected_len = if key.is_some() { 8 + 32 } else { 8 };
    if body.len() != expected_len {
        return Err(ClientEpochFileError::Invalid {
            path: path.to_path_buf(),
            reason: "invalid client epoch file length".into(),
        });
    }
    let epoch_bytes: [u8; 8] = body[..8]
        .try_into()
        .map_err(|_| ClientEpochFileError::Invalid {
            path: path.to_path_buf(),
            reason: "invalid client epoch value".into(),
        })?;
    if let Some(key) = key {
        let tag: [u8; 32] = body[8..]
            .try_into()
            .map_err(|_| ClientEpochFileError::Invalid {
                path: path.to_path_buf(),
                reason: "invalid client epoch tag".into(),
            })?;
        let expected = key.scoped_record_tag(CLIENT_EPOCH_TAG_DOMAIN, 0, &[], &epoch_bytes);
        if !tags_equal(&expected, &tag) {
            return Err(ClientEpochFileError::Invalid {
                path: path.to_path_buf(),
                reason: "client epoch authentication failed".into(),
            });
        }
    }
    let epoch = u64::from_be_bytes(epoch_bytes);
    if epoch == 0 {
        return Err(ClientEpochFileError::Invalid {
            path: path.to_path_buf(),
            reason: "client epoch must be non-zero".into(),
        });
    }
    Ok(epoch)
}

fn encode_epoch_primary(epoch: u64, key: Option<&ReplicationKey>) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(CLIENT_EPOCH_MAGIC.len() + 8 + 32);
    bytes.extend_from_slice(CLIENT_EPOCH_MAGIC);
    let epoch_bytes = epoch.to_be_bytes();
    bytes.extend_from_slice(&epoch_bytes);
    if let Some(key) = key {
        bytes.extend_from_slice(&key.scoped_record_tag(
            CLIENT_EPOCH_TAG_DOMAIN,
            0,
            &[],
            &epoch_bytes,
        ));
    }
    bytes
}

/// Durable, anchored client epoch for scoped session/epoch protocols.
///
/// The primary file keeps the `VOXYEPOCH\x01` layout (keyed tag when a key is
/// supplied); a sibling `.anchor` stores the generation and an anchor tag over
/// the primary, so primary-only rollback, companion/primary deletion, tamper
/// and torn writes fail closed. Updates hold a sibling inter-process lock,
/// re-read the current epoch and persist only a strictly higher epoch before
/// returning.
///
/// **Limits:** restoring **both** primary and companion to an older authentic
/// consistent pair (full-pair rollback) passes consistency checks and can
/// replay an older server epoch; deleting the whole pair is indistinguishable
/// from fresh state. Detecting either requires an external monotonic anchor.
/// Unlocked loads boundedly retry transient torn-pair gaps from a concurrent
/// writer and then fail closed on a persistent mismatch.
#[derive(Debug)]
pub struct PersistentClientEpoch {
    path: PathBuf,
    key: Option<ReplicationKey>,
    epoch: u64,
}

impl PersistentClientEpoch {
    /// Loads the anchored client epoch; absent primary+anchor starts at `0`.
    /// Bounded-retries transient torn-pair gaps from concurrent updates.
    /// # Errors
    /// Rejects unreadable/malformed/tampered/primary-only-rolled-back pairs and
    /// lock errors; an older internally consistent full pair is accepted (the
    /// documented full-pair rollback limit).
    pub fn load(
        path: impl Into<PathBuf>,
        key: Option<&ReplicationKey>,
    ) -> Result<Self, ClientEpochFileError> {
        let path = path.into();
        let epoch = match read_anchored_pair_retry(&path, key, CLIENT_EPOCH_TAG_DOMAIN) {
            Ok(Some((bytes, _))) => parse_epoch_primary(&path, &bytes, key)?,
            Ok(None) => 0,
            Err(error) => return Err(map_epoch_anchor_error(&path, error)),
        };
        Ok(Self {
            path,
            key: key.cloned(),
            epoch,
        })
    }

    /// Durable epoch path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Highest persisted epoch loaded or accepted by this handle.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Atomically persists a strictly higher server epoch under the epoch
    /// sibling lock, re-reading on-disk state so concurrent processes converge
    /// on the maximum epoch. Equal epochs are a no-op; lower epochs are stale.
    /// # Errors
    /// Rejects zero/stale epochs, corrupt or unanchored pairs, lock timeouts
    /// and write failures.
    pub fn accept(&mut self, epoch: u64) -> Result<(), ClientEpochFileError> {
        if epoch == 0 {
            return Err(ClientEpochFileError::Invalid {
                path: self.path.clone(),
                reason: "client epoch must be non-zero".into(),
            });
        }
        if epoch < self.epoch {
            return Err(ClientEpochFileError::Stale {
                epoch,
                stored: self.epoch,
            });
        }
        let _lock = acquire_sibling_lock(&self.path, "auth.epoch")
            .map_err(|error| map_epoch_lock_error(&self.path, error))?;
        let on_disk =
            match read_anchored_pair(&self.path, self.key.as_ref(), CLIENT_EPOCH_TAG_DOMAIN) {
                Ok(Some((bytes, _))) => parse_epoch_primary(&self.path, &bytes, self.key.as_ref())?,
                Ok(None) => 0,
                Err(error) => return Err(map_epoch_anchor_error(&self.path, error)),
            };
        let stored = self.epoch.max(on_disk);
        if epoch < stored {
            return Err(ClientEpochFileError::Stale { epoch, stored });
        }
        if epoch == stored {
            self.epoch = stored;
            return Ok(());
        }
        let bytes = encode_epoch_primary(epoch, self.key.as_ref());
        write_anchored_primary(
            &self.path,
            self.key.as_ref(),
            CLIENT_EPOCH_TAG_DOMAIN,
            &bytes,
        )
        .map_err(|error| map_epoch_anchor_error(&self.path, error))?;
        self.epoch = epoch;
        Ok(())
    }
}

/// One-shot helper for clients that receive a server epoch (for example the
/// scoped character snapshot APIs) and want durable epoch persistence.
/// # Errors
/// Propagates [`PersistentClientEpoch::load`] / [`PersistentClientEpoch::accept`].
pub fn persist_client_epoch(
    path: impl Into<PathBuf>,
    key: Option<&ReplicationKey>,
    epoch: u64,
) -> Result<u64, ClientEpochFileError> {
    let mut state = PersistentClientEpoch::load(path, key)?;
    state.accept(epoch)?;
    Ok(state.epoch())
}

impl AuthenticatedPredictionClient {
    /// Current session id; changes on [`Self::reset`] (new connection).
    #[must_use]
    pub const fn session_id(&self) -> u64 {
        self.client.session_id()
    }

    /// Last validated server epoch, or `0` before the first scoped full reply.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.client.epoch()
    }

    /// Builds a scoped prediction request carrying session/epoch and baseline.
    #[must_use]
    pub fn request_scoped(&self) -> ScopedRequest {
        self.client.request_scoped()
    }

    /// Attaches a durable anchored epoch file. The loaded epoch seeds the
    /// client's epoch baseline so stale replies are rejected immediately, and
    /// every accepted scoped reply persists a higher epoch before the staged
    /// client state and replay watermark are committed.
    /// # Errors
    /// Propagates [`PersistentClientEpoch::load`] errors.
    pub fn with_persistent_epoch(
        mut self,
        path: impl Into<PathBuf>,
    ) -> Result<Self, ClientEpochFileError> {
        let state = PersistentClientEpoch::load(path, Some(&self.key))?;
        self.client.epoch = state.epoch();
        self.persistent_epoch = Some(state);
        Ok(self)
    }

    /// Creates a client with durable replay watermark and durable epoch files.
    /// # Errors
    /// Propagates watermark or epoch loading/validation errors.
    pub fn with_persistent_session(
        key: ReplicationKey,
        watermark_path: impl Into<PathBuf>,
        epoch_path: impl Into<PathBuf>,
    ) -> Result<Self, DocumentError> {
        let client = Self::with_persistent_watermark(key, watermark_path)
            .map_err(|error| DocumentError::Invalid(error.to_string()))?;
        client
            .with_persistent_epoch(epoch_path)
            .map_err(|error| DocumentError::Invalid(error.to_string()))
    }
}

/// Persists a prediction client's anchored epoch and replay watermark before
/// its staged state is committed. Any error aborts before in-memory state or
/// nonce watermarks advance.
pub(crate) fn persist_prediction_state(
    epoch_state: &mut Option<PersistentClientEpoch>,
    persistent: &mut Option<PersistentWatermark>,
    epoch: u64,
    nonce: u64,
) -> Result<(), DocumentError> {
    if let Some(epoch_state) = epoch_state {
        epoch_state
            .accept(epoch)
            .map_err(|error| DocumentError::Invalid(error.to_string()))?;
    }
    if let Some(persistent) = persistent {
        persistent
            .accept(nonce)
            .map_err(|error| DocumentError::Invalid(error.to_string()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "voxy-scene-hardening-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_key(seed: u8) -> ReplicationKey {
        ReplicationKey::from_bytes([seed; 32])
    }

    #[test]
    fn companions_detect_rollback_deletion_partial_write_and_tamper() {
        let dir = temp_dir("anchors");
        let key = make_key(0x71);
        let other = make_key(0x72);
        let path = dir.join("state");
        let anchor_path = state_anchor_path(&path);
        let mut epoch = PersistentClientEpoch::load(&path, Some(&key)).unwrap();
        assert_eq!(epoch.epoch(), 0);
        assert!(!path.exists() && !anchor_path.exists());

        epoch.accept(5).unwrap();
        let primary5 = std::fs::read(&path).unwrap();
        let anchor5 = std::fs::read(&anchor_path).unwrap();
        assert_eq!(anchor5.len(), STATE_ANCHOR_BYTES);
        epoch.accept(9).unwrap();
        let primary9 = std::fs::read(&path).unwrap();
        let anchor9 = std::fs::read(&anchor_path).unwrap();
        assert_ne!(primary5, primary9);
        assert_ne!(anchor5, anchor9);

        // Roll back only the primary: the newer anchor rejects it.
        std::fs::write(&path, &primary5).unwrap();
        assert!(PersistentClientEpoch::load(&path, Some(&key)).is_err());
        // Torn crash litter: new primary + old anchor, and old primary + new anchor.
        std::fs::write(&path, &primary9).unwrap();
        std::fs::write(&anchor_path, &anchor5).unwrap();
        assert!(PersistentClientEpoch::load(&path, Some(&key)).is_err());
        std::fs::write(&path, &primary5).unwrap();
        std::fs::write(&anchor_path, &anchor9).unwrap();
        assert!(PersistentClientEpoch::load(&path, Some(&key)).is_err());
        // Tampered anchor tag.
        let mut bad_anchor = anchor9.clone();
        *bad_anchor.last_mut().unwrap() ^= 0x80;
        std::fs::write(&path, &primary9).unwrap();
        std::fs::write(&anchor_path, &bad_anchor).unwrap();
        assert!(PersistentClientEpoch::load(&path, Some(&key)).is_err());
        // Wrong key cannot authenticate the anchor.
        std::fs::write(&anchor_path, &anchor9).unwrap();
        assert!(PersistentClientEpoch::load(&path, Some(&other)).is_err());
        // Deleted primary with a surviving anchor, and deleted companion with a
        // surviving primary, both fail closed.
        std::fs::remove_file(&path).unwrap();
        assert!(PersistentClientEpoch::load(&path, Some(&key)).is_err());
        std::fs::write(&path, &primary9).unwrap();
        std::fs::remove_file(&anchor_path).unwrap();
        assert!(PersistentClientEpoch::load(&path, Some(&key)).is_err());
        // Restoring the consistent pair loads the higher epoch.
        std::fs::write(&anchor_path, &anchor9).unwrap();
        assert_eq!(
            PersistentClientEpoch::load(&path, Some(&key))
                .unwrap()
                .epoch(),
            9
        );
        // Deleting the whole trusted state (both files) is the documented
        // inherent limit: state restarts as fresh.
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&anchor_path).unwrap();
        assert_eq!(
            PersistentClientEpoch::load(&path, Some(&key))
                .unwrap()
                .epoch(),
            0
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn epoch_accept_is_monotonic_and_supports_unkeyed_and_keyed_storage() {
        let dir = temp_dir("epoch");
        let key = make_key(0x73);
        let path = dir.join("auth.epoch");
        let mut epoch = PersistentClientEpoch::load(&path, Some(&key)).unwrap();
        epoch.accept(4).unwrap();
        assert_eq!(
            PersistentClientEpoch::load(&path, Some(&key))
                .unwrap()
                .epoch(),
            4
        );
        assert!(
            epoch.accept(4).is_ok(),
            "equal epoch is an idempotent no-op"
        );
        assert_eq!(
            epoch.accept(3).unwrap_err().to_string(),
            "stale server epoch 3; persisted client epoch is 4"
        );
        assert!(epoch.accept(0).is_err());
        // Reload with another key or keyless rejects the anchored pair.
        assert!(PersistentClientEpoch::load(&path, Some(&make_key(0x74))).is_err());
        assert!(PersistentClientEpoch::load(&path, None).is_err());
        epoch.accept(5).unwrap();
        assert_eq!(persist_client_epoch(&path, Some(&key), 7).unwrap(), 7);
        assert_eq!(
            PersistentClientEpoch::load(&path, Some(&key))
                .unwrap()
                .epoch(),
            7
        );

        let plain = dir.join("plain.epoch");
        let mut plain_epoch = PersistentClientEpoch::load(&plain, None).unwrap();
        plain_epoch.accept(9).unwrap();
        assert_eq!(
            PersistentClientEpoch::load(&plain, None).unwrap().epoch(),
            9
        );
        assert!(PersistentClientEpoch::load(&plain, Some(&key)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn epoch_lock_serializes_concurrent_accepts_and_keeps_maximum() {
        let dir = temp_dir("epoch-lock");
        let key = make_key(0x75);
        let path = dir.join("auth.epoch");
        {
            let mut initial = PersistentClientEpoch::load(&path, Some(&key)).unwrap();
            initial.accept(100).unwrap();
        }
        let barrier = Arc::new(std::sync::Barrier::new(6));
        let handles: Vec<_> = (0..6_u64)
            .map(|index| {
                let path = path.clone();
                let key = key.clone();
                let barrier = Arc::clone(&barrier);
                std::thread::spawn(move || {
                    let mut epoch = PersistentClientEpoch::load(&path, Some(&key)).unwrap();
                    barrier.wait();
                    let target = 200 + index;
                    let _ = epoch.accept(target);
                    target
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        let persisted = PersistentClientEpoch::load(&path, Some(&key)).unwrap();
        assert_eq!(persisted.epoch(), 205);
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".lock") || name.contains(".tmp"))
            .collect();
        assert!(
            leftovers.is_empty(),
            "lock/temporary leftovers: {leftovers:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn full_pair_rollback_replays_older_epoch_and_is_a_documented_inherent_limit() {
        let dir = temp_dir("epoch-full-pair");
        let key = make_key(0x76);
        let path = dir.join("auth.epoch");
        let anchor = state_anchor_path(&path);
        let mut epoch = PersistentClientEpoch::load(&path, Some(&key)).unwrap();
        epoch.accept(5).unwrap();
        let primary5 = std::fs::read(&path).unwrap();
        let anchor5 = std::fs::read(&anchor).unwrap();
        epoch.accept(9).unwrap();
        assert_ne!(std::fs::read(&path).unwrap(), primary5);

        // Restoring BOTH files to the older internally consistent authentic pair
        // passes the companion checks: this is the documented full-pair rollback
        // limit (no external monotonic anchor can distinguish it from current
        // state). It allows an older epoch (7 < pre-rollback 9) to be replayed.
        std::fs::write(&path, &primary5).unwrap();
        std::fs::write(&anchor, &anchor5).unwrap();
        let mut rolled_back = PersistentClientEpoch::load(&path, Some(&key)).unwrap();
        assert_eq!(rolled_back.epoch(), 5);
        rolled_back.accept(7).unwrap();
        assert_eq!(rolled_back.epoch(), 7);
        assert_eq!(
            PersistentClientEpoch::load(&path, Some(&key))
                .unwrap()
                .epoch(),
            7
        );

        // Primary-only rollback, torn writes and partial deletion still fail
        // closed (covered in detail by the companion regression test too).
        std::fs::write(&path, &primary5).unwrap();
        assert!(PersistentClientEpoch::load(&path, Some(&key)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unlocked_epoch_loads_retry_transient_torn_pairs_and_fail_closed_on_mismatch() {
        let dir = temp_dir("epoch-reader-writer");
        let key = make_key(0x77);
        let path = dir.join("auth.epoch");
        let anchor = state_anchor_path(&path);
        {
            let mut initial = PersistentClientEpoch::load(&path, Some(&key)).unwrap();
            initial.accept(100).unwrap();
        }
        let primary100 = std::fs::read(&path).unwrap();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let writer_path = path.clone();
        let writer_key = key.clone();
        let writer_barrier = Arc::clone(&barrier);
        let writer_done = Arc::clone(&done);
        let writer = std::thread::spawn(move || {
            let mut state = PersistentClientEpoch::load(&writer_path, Some(&writer_key)).unwrap();
            writer_barrier.wait();
            for step in 1..=40_u64 {
                state.accept(100 + step).unwrap();
            }
            writer_done.store(true, Ordering::Release);
        });
        let reader_path = path.clone();
        let reader_key = key.clone();
        let reader_barrier = Arc::clone(&barrier);
        let reader_done = Arc::clone(&done);
        let reader = std::thread::spawn(move || {
            reader_barrier.wait();
            let mut last = 100_u64;
            let mut reads = 0_usize;
            while !reader_done.load(Ordering::Acquire) || reads < 25 {
                let loaded = PersistentClientEpoch::load(&reader_path, Some(&reader_key))
                    .expect("unlocked reader must retry transient torn-pair gaps");
                let epoch = loaded.epoch();
                assert!(
                    epoch >= last && epoch <= 140,
                    "observed non-monotonic/out-of-range epoch {epoch} after {last}"
                );
                last = epoch;
                reads += 1;
            }
            (last, reads)
        });
        writer.join().unwrap();
        let (last, reads) = reader.join().unwrap();
        assert!(reads >= 25);
        assert!(last <= 140);
        assert_eq!(
            PersistentClientEpoch::load(&path, Some(&key))
                .unwrap()
                .epoch(),
            140
        );

        // A persistent mismatch is retried for a bounded interval and still
        // fails closed; it is not mistaken for a transient torn pair.
        let final_primary = std::fs::read(&path).unwrap();
        std::fs::write(&path, &primary100).unwrap();
        assert!(anchor.exists());
        let started = std::time::Instant::now();
        let error = PersistentClientEpoch::load(&path, Some(&key)).unwrap_err();
        assert!(
            error.to_string().contains("anchor"),
            "unexpected mismatch error: {error}"
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "bounded retry took too long: {:?}",
            started.elapsed()
        );
        std::fs::write(&path, &final_primary).unwrap();
        assert_eq!(
            PersistentClientEpoch::load(&path, Some(&key))
                .unwrap()
                .epoch(),
            140
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn identity_session_derivation_is_deterministic_nonzero_and_separated() {
        let a = derive_session_id(b"controller-certificate");
        assert_ne!(a, 0);
        assert_eq!(a, derive_session_id(b"controller-certificate"));
        assert_ne!(a, derive_session_id(b"spectator-certificate"));
        assert_ne!(derive_session_id(b""), 0);
    }
}
