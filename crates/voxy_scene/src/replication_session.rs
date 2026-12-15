//! High-level authoritative replication session over the existing snapshot/delta primitives.
//!
//! The server keeps bounded history and answers baseline requests; the client verifies
//! every full/delta state digest before replacing its confirmed snapshot. Dropped frames
//! and reconnects repeat a baseline request; the caller owns transport/timeout policy.
//! Keyed reply authentication/replay protection uses [`ReplicationKey`](crate::ReplicationKey).
//!
//! Legacy v1 frames (`VXSB\x01`, `VXSP\x02`, length-prefixed [`SnapshotUpdate`],
//! `VXSR\x01/02`) are unchanged. Scoped v2 frames (`VXSB\x02`/`VXSP\x03` requests,
//! `VXSA\x02`/`VXSP\x04` unkeyed replies, `VXSR\x08`/`VXSR\x09` keyed replies) carry
//! client session id + last accepted server epoch; epoch changes require a full
//! snapshot, stale epochs/wrong sessions are rejected, and keyed tags cover both.
use crate::replication::{
    AuthenticatedPredictionClient, PredictionClient, PredictionUpdate, read_payload,
    validate_prediction_ticks, write_payload,
};
use crate::replication_session_auth::{
    ReplicationKey, SCOPED_PREDICTION_TAG_DOMAIN, SCOPED_SNAPSHOT_TAG_DOMAIN, tags_equal,
};
use crate::{
    ComponentRegistry, DocumentError, LoadedScene, SceneDeltaStreamError, SnapshotBaseline,
    SnapshotRollbackBuffer, SnapshotUpdate, TickSnapshot,
};
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub struct ReplicationServer {
    history: SnapshotRollbackBuffer,
    max_bytes: usize,
    epoch: u64,
}

impl ReplicationServer {
    /// Creates a server with a new epoch: Unix nanos plus a process-local counter
    /// natively (normally increasing across restarts), or a deterministic non-zero
    /// counter on wasm32. Use [`Self::with_epoch`] for explicit/persisted epochs.
    #[must_use]
    pub fn new(max_history: usize, max_bytes: usize) -> Self {
        Self::with_epoch(max_history, max_bytes, next_server_epoch())
    }

    /// Creates a server instance with an explicit non-zero epoch. Clients treat a
    /// lower epoch than the last accepted one as stale and require a full snapshot
    /// for a higher epoch.
    /// # Panics
    /// Panics when `epoch` is zero (reserved for legacy/unknown).
    #[must_use]
    pub fn with_epoch(max_history: usize, max_bytes: usize, epoch: u64) -> Self {
        assert!(epoch != LEGACY_EPOCH, "server epoch must be non-zero");
        Self {
            history: SnapshotRollbackBuffer::new(max_history),
            max_bytes,
            epoch,
        }
    }

    /// Current server-instance epoch.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Explicitly changes the server epoch, forcing clients to full-resync.
    /// # Errors
    /// Rejects zero, which is reserved for legacy/unknown epochs.
    pub fn set_epoch(&mut self, epoch: u64) -> Result<(), DocumentError> {
        if epoch == LEGACY_EPOCH {
            return Err(DocumentError::Invalid("invalid server epoch".into()));
        }
        self.epoch = epoch;
        Ok(())
    }

    /// Records a new authoritative snapshot.
    /// # Errors
    /// Rejects invalid snapshots and non-monotonic ticks before eviction.
    pub fn publish(&mut self, snapshot: TickSnapshot) -> Result<(), DocumentError> {
        snapshot.validate_wire()?;
        self.history.push(snapshot)
    }

    /// Selects a full/delta/up-to-date reply for a client baseline.
    /// # Errors
    /// Rejects an empty history.
    pub fn reply(
        &self,
        baseline: SnapshotBaseline,
    ) -> Result<SnapshotUpdate<'static>, DocumentError> {
        let confirmed = match baseline {
            SnapshotBaseline::Full => None,
            SnapshotBaseline::Confirmed { tick, state_crc32c } => Some((tick, state_crc32c)),
        };
        self.history
            .update_for_confirmed(confirmed)
            .map(SnapshotUpdate::into_owned)
            .ok_or_else(|| DocumentError::Invalid("authoritative history is empty".into()))
    }

    /// Reads one baseline request from and writes its reply to the same stream.
    /// # Errors
    /// Propagates stream, framing and document validation failures.
    pub fn serve_update(
        &self,
        stream: &mut (impl Read + Write),
    ) -> Result<(), SceneDeltaStreamError> {
        self.history.serve_update(stream, self.max_bytes)
    }

    #[must_use]
    pub fn history_len(&self) -> usize {
        self.history.len()
    }
}

#[derive(Debug)]
pub struct ReplicationClient {
    confirmed: Option<TickSnapshot>,
    last_nonce: Option<u64>,
    session_id: u64,
    epoch: u64,
}

impl Default for ReplicationClient {
    fn default() -> Self {
        Self {
            confirmed: None,
            last_nonce: None,
            session_id: next_client_session_id(),
            epoch: LEGACY_EPOCH,
        }
    }
}

impl ReplicationClient {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a client with an explicit non-zero session id (useful for
    /// deterministic reconnect/session tests). Epoch starts unknown (`0`).
    /// # Errors
    /// Rejects zero session ids.
    pub fn with_session(session_id: u64) -> Result<Self, DocumentError> {
        if session_id == 0 {
            return Err(DocumentError::Invalid(
                "invalid replication session id".into(),
            ));
        }
        Ok(Self {
            session_id,
            ..Self::default()
        })
    }

    /// Current client session id, unique per client connection/session.
    #[must_use]
    pub const fn session_id(&self) -> u64 {
        self.session_id
    }

    /// Last validated server epoch, or `0` before the first accepted scoped
    /// full reply.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Builds a scoped snapshot request carrying this session's id, last
    /// accepted epoch and current baseline.
    #[must_use]
    pub fn request_scoped(&self) -> ScopedRequest {
        ScopedRequest {
            session_id: self.session_id,
            epoch: self.epoch,
            baseline: self.request(),
        }
    }

    #[must_use]
    pub fn request(&self) -> SnapshotBaseline {
        match &self.confirmed {
            Some(snapshot) => SnapshotBaseline::Confirmed {
                tick: snapshot.tick,
                state_crc32c: snapshot.state_crc32c,
            },
            None => SnapshotBaseline::Full,
        }
    }

    /// Applies an authoritative reply after validating its full/delta digest.
    /// # Errors
    /// Rejects deltas without a confirmed baseline, stale/divergent bases and
    /// post-apply checksum mismatches.
    pub fn accept(&mut self, update: SnapshotUpdate<'_>) -> Result<(), DocumentError> {
        match update {
            SnapshotUpdate::UpToDate if self.confirmed.is_none() => Err(DocumentError::Invalid(
                "acknowledgement without a baseline".into(),
            )),
            SnapshotUpdate::UpToDate => Ok(()),
            SnapshotUpdate::Full(snapshot) => {
                snapshot.validate_wire()?;
                if let Some(base) = &self.confirmed {
                    if snapshot.tick < base.tick {
                        return Err(DocumentError::Invalid("stale full snapshot".into()));
                    }
                    if snapshot.tick == base.tick && snapshot.state_crc32c != base.state_crc32c {
                        return Err(DocumentError::Invalid(
                            "authoritative state changed within a confirmed tick".into(),
                        ));
                    }
                }
                self.confirmed = Some(snapshot.into_owned());
                Ok(())
            }
            SnapshotUpdate::Delta(delta) => {
                delta.validate_wire()?;
                let base = self
                    .confirmed
                    .as_ref()
                    .ok_or_else(|| DocumentError::Invalid("delta without a baseline".into()))?;
                self.confirmed = Some(delta.apply(base)?);
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn confirmed(&self) -> Option<&TickSnapshot> {
        self.confirmed.as_ref()
    }

    /// Starts a new connection/session: clears the confirmed baseline and
    /// nonce, assigns a fresh session id and preserves the last accepted server
    /// epoch so stale/older servers cannot downgrade the client.
    pub fn reset(&mut self) {
        self.confirmed = None;
        self.last_nonce = None;
        self.session_id = next_client_session_id();
    }

    /// Highest authenticated server nonce accepted in this session.
    #[must_use]
    pub fn last_nonce(&self) -> Option<u64> {
        self.last_nonce
    }

    pub(crate) fn set_last_nonce(&mut self, nonce: u64) {
        self.last_nonce = Some(nonce);
    }
}

impl SnapshotUpdate<'_> {
    /// Clones borrowed full snapshots so the reply can outlive server history.
    #[must_use]
    pub fn into_owned(self) -> SnapshotUpdate<'static> {
        match self {
            Self::UpToDate => SnapshotUpdate::UpToDate,
            Self::Full(snapshot) => {
                SnapshotUpdate::Full(std::borrow::Cow::Owned(snapshot.into_owned()))
            }
            Self::Delta(delta) => SnapshotUpdate::Delta(delta),
        }
    }
}

// Scoped epoch/session replication protocol (additive v2; legacy v1 unchanged).

/// Reserved marker for legacy/unknown epochs.
pub const LEGACY_EPOCH: u64 = 0;
/// Scoped snapshot request: header + session id + epoch + baseline.
pub const SCOPED_SNAPSHOT_REQUEST_HEADER: [u8; 5] = *b"VXSB\x02";
/// Scoped prediction request: header + session id + epoch + baseline.
pub const SCOPED_PREDICTION_REQUEST_HEADER: [u8; 5] = *b"VXSP\x03";
/// Unkeyed scoped snapshot reply: header + session id + epoch + length + update.
pub const SCOPED_SNAPSHOT_REPLY_HEADER: [u8; 5] = *b"VXSA\x02";
/// Unkeyed scoped prediction reply: header + session + epoch + ack ticks + update.
pub const SCOPED_PREDICTION_REPLY_HEADER: [u8; 5] = *b"VXSP\x04";
/// Keyed scoped snapshot record: `VXSR\x08` + session/epoch prefix + nonce + tag + payload.
pub const SCOPED_AUTHENTICATED_SNAPSHOT_HEADER: [u8; 5] = *b"VXSR\x08";
/// Keyed scoped prediction record: `VXSR\x09` + session/epoch/ack prefix + nonce + tag + payload.
pub const SCOPED_AUTHENTICATED_PREDICTION_HEADER: [u8; 5] = *b"VXSR\x09";

const SCOPED_SNAPSHOT_REPLY_FIXED: usize = 5 + 16 + 4;
const SCOPED_PREDICTION_REPLY_FIXED: usize = 5 + 16 + 24 + 4;
const SCOPED_AUTH_SNAPSHOT_FIXED: usize = 5 + 16 + 8 + 32 + 4;
const SCOPED_AUTH_PREDICTION_FIXED: usize = 5 + 40 + 8 + 32 + 4;

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_SERVER_EPOCH: AtomicU64 = AtomicU64::new(1);

#[cfg(not(target_arch = "wasm32"))]
fn unix_nanos() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

#[cfg(any(target_arch = "wasm32", test))]
fn wasm_counter_fallback(counter: u64) -> u64 {
    counter.max(1)
}

/// Generates a unique non-zero client session id: wall-clock nanos, process id
/// and a counter natively; a deterministic process-local counter on wasm32.
pub(crate) fn next_client_session_id() -> u64 {
    let counter = NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed);
    #[cfg(target_arch = "wasm32")]
    let mixed = wasm_counter_fallback(counter);
    #[cfg(not(target_arch = "wasm32"))]
    let mixed = unix_nanos().rotate_left(21)
        ^ (u64::from(std::process::id()) << 32)
        ^ counter.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if mixed == 0 { counter.max(1) } else { mixed }
}

fn next_server_epoch() -> u64 {
    let counter = NEXT_SERVER_EPOCH.fetch_add(1, Ordering::Relaxed);
    #[cfg(target_arch = "wasm32")]
    let epoch = wasm_counter_fallback(counter);
    #[cfg(not(target_arch = "wasm32"))]
    let epoch = unix_nanos().saturating_add(counter & 0xffff);
    epoch.max(1)
}

fn read_u64(reader: &mut impl Read) -> io::Result<u64> {
    let mut bytes = [0u8; 8];
    reader.read_exact(&mut bytes)?;
    Ok(u64::from_be_bytes(bytes))
}

fn write_u64(writer: &mut impl Write, value: u64) -> io::Result<()> {
    writer.write_all(&value.to_be_bytes())
}

fn read_scoped_baseline(reader: &mut impl Read) -> io::Result<SnapshotBaseline> {
    let mut bytes = [0u8; 13];
    reader.read_exact(&mut bytes)?;
    let tick = u64::from_be_bytes(bytes[1..9].try_into().expect("baseline tick"));
    let state_crc32c = u32::from_be_bytes(bytes[9..13].try_into().expect("baseline crc"));
    match bytes[0] {
        0 if tick == 0 && state_crc32c == 0 => Ok(SnapshotBaseline::Full),
        1 => Ok(SnapshotBaseline::Confirmed { tick, state_crc32c }),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid scoped baseline request",
        )),
    }
}

fn write_scoped_baseline(baseline: SnapshotBaseline, writer: &mut impl Write) -> io::Result<()> {
    let mut bytes = [0u8; 13];
    if let SnapshotBaseline::Confirmed { tick, state_crc32c } = baseline {
        bytes[0] = 1;
        bytes[1..9].copy_from_slice(&tick.to_be_bytes());
        bytes[9..13].copy_from_slice(&state_crc32c.to_be_bytes());
    }
    writer.write_all(&bytes)
}

fn scoped_snapshot_prefix(session_id: u64, epoch: u64) -> [u8; 16] {
    let mut prefix = [0u8; 16];
    prefix[..8].copy_from_slice(&session_id.to_be_bytes());
    prefix[8..].copy_from_slice(&epoch.to_be_bytes());
    prefix
}

fn scoped_prediction_prefix(
    session_id: u64,
    epoch: u64,
    applied_sequence: u64,
    applied_tick: u64,
    state_tick: u64,
) -> [u8; 40] {
    let mut prefix = [0u8; 40];
    prefix[..8].copy_from_slice(&session_id.to_be_bytes());
    prefix[8..16].copy_from_slice(&epoch.to_be_bytes());
    prefix[16..24].copy_from_slice(&applied_sequence.to_be_bytes());
    prefix[24..32].copy_from_slice(&applied_tick.to_be_bytes());
    prefix[32..].copy_from_slice(&state_tick.to_be_bytes());
    prefix
}

fn scoped_error(message: &'static str) -> SceneDeltaStreamError {
    DocumentError::Invalid(message.into()).into()
}

/// Validates a scoped reply against the client's session/epoch state.
/// Returns `true` when the reply establishes a new (strictly higher) epoch;
/// callers must accept only a validated full snapshot in that case.
fn validate_scoped_reply(
    current_session: u64,
    current_epoch: u64,
    reply_session: u64,
    reply_epoch: u64,
    update: &SnapshotUpdate<'_>,
) -> Result<bool, DocumentError> {
    if reply_session != current_session {
        return Err(DocumentError::Invalid(
            "replication session mismatch".into(),
        ));
    }
    if reply_epoch == LEGACY_EPOCH {
        return Err(DocumentError::Invalid("invalid server epoch".into()));
    }
    if current_epoch != LEGACY_EPOCH && reply_epoch < current_epoch {
        return Err(DocumentError::Invalid("stale server epoch".into()));
    }
    let changed = reply_epoch != current_epoch;
    if changed && !matches!(update, SnapshotUpdate::Full(_)) {
        return Err(DocumentError::Invalid(
            "epoch change requires a full snapshot".into(),
        ));
    }
    Ok(changed)
}

/// Validates a scoped request on the server and returns whether the reply must
/// be forced to a full snapshot.
fn validate_scoped_request(
    server_epoch: u64,
    expected_session: Option<u64>,
    request: &ScopedRequest,
) -> Result<bool, DocumentError> {
    if request.session_id == 0 {
        return Err(DocumentError::Invalid(
            "invalid replication session id".into(),
        ));
    }
    if let Some(expected) = expected_session
        && expected != request.session_id
    {
        return Err(DocumentError::Invalid(
            "replication session mismatch".into(),
        ));
    }
    if request.epoch > server_epoch {
        return Err(DocumentError::Invalid("stale server epoch".into()));
    }
    Ok(request.epoch != server_epoch)
}

/// Kind of scoped replication request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopedRequestKind {
    Snapshot,
    Prediction,
}

/// Scoped request carrying client session id, last accepted epoch and baseline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopedRequest {
    pub session_id: u64,
    pub epoch: u64,
    pub baseline: SnapshotBaseline,
}

impl ScopedRequest {
    /// Creates a scoped request with a validated non-zero session id.
    /// # Errors
    /// Rejects zero session ids.
    pub fn new(
        session_id: u64,
        epoch: u64,
        baseline: SnapshotBaseline,
    ) -> Result<Self, DocumentError> {
        if session_id == 0 {
            return Err(DocumentError::Invalid(
                "invalid replication session id".into(),
            ));
        }
        Ok(Self {
            session_id,
            epoch,
            baseline,
        })
    }

    /// Writes a scoped snapshot baseline request (`VXSB\x02`).
    /// # Errors
    /// Propagates I/O failures.
    pub fn write_snapshot_request(&self, writer: &mut impl Write) -> io::Result<()> {
        self.write_request(ScopedRequestKind::Snapshot, writer)
    }

    /// Writes a scoped prediction baseline request (`VXSP\x03`).
    /// # Errors
    /// Propagates I/O failures.
    pub fn write_prediction_request(&self, writer: &mut impl Write) -> io::Result<()> {
        self.write_request(ScopedRequestKind::Prediction, writer)
    }

    fn write_request(&self, kind: ScopedRequestKind, writer: &mut impl Write) -> io::Result<()> {
        let header = match kind {
            ScopedRequestKind::Snapshot => SCOPED_SNAPSHOT_REQUEST_HEADER,
            ScopedRequestKind::Prediction => SCOPED_PREDICTION_REQUEST_HEADER,
        };
        writer.write_all(&header)?;
        write_u64(writer, self.session_id)?;
        write_u64(writer, self.epoch)?;
        write_scoped_baseline(self.baseline, writer)
    }

    /// Reads a scoped request header and body from `reader`.
    /// # Errors
    /// Rejects non-scoped headers, malformed bodies and I/O failures.
    pub fn read_entry(reader: &mut impl Read) -> io::Result<(ScopedRequestKind, Self)> {
        let mut header = [0u8; 5];
        reader.read_exact(&mut header)?;
        let kind = if header == SCOPED_SNAPSHOT_REQUEST_HEADER {
            ScopedRequestKind::Snapshot
        } else if header == SCOPED_PREDICTION_REQUEST_HEADER {
            ScopedRequestKind::Prediction
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid scoped replication request header",
            ));
        };
        let request = Self::read_body(kind, reader)?;
        Ok((kind, request))
    }

    /// Reads the fixed-size scoped request body after the caller has consumed
    /// the 5-byte header.
    /// # Errors
    /// Rejects malformed bodies and I/O failures.
    pub fn read_body(kind: ScopedRequestKind, reader: &mut impl Read) -> io::Result<Self> {
        let _ = kind;
        let session_id = read_u64(reader)?;
        let epoch = read_u64(reader)?;
        let baseline = read_scoped_baseline(reader)?;
        Ok(Self {
            session_id,
            epoch,
            baseline,
        })
    }
}

/// Unkeyed scoped snapshot reply carrying session id, epoch and update.
#[derive(Debug)]
pub struct ScopedSnapshotReply {
    pub session_id: u64,
    pub epoch: u64,
    pub update: SnapshotUpdate<'static>,
}

impl ScopedSnapshotReply {
    /// Writes the `VXSA\x02` scoped snapshot reply, bounded by `max_bytes`.
    /// # Errors
    /// Rejects invalid/oversized updates and I/O failures.
    pub fn write_frame(
        &self,
        writer: &mut impl Write,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        let payload = self.update.encode_wire()?;
        if SCOPED_SNAPSHOT_REPLY_FIXED + payload.len() > max_bytes {
            return Err(SceneDeltaStreamError::Length);
        }
        writer.write_all(&SCOPED_SNAPSHOT_REPLY_HEADER)?;
        write_u64(writer, self.session_id)?;
        write_u64(writer, self.epoch)?;
        write_payload(writer, &payload)
    }

    /// Reads a `VXSA\x02` scoped snapshot reply within `max_bytes`.
    /// # Errors
    /// Rejects malformed/non-canonical/oversized frames and I/O failures.
    pub fn read_frame(
        reader: &mut impl Read,
        max_bytes: usize,
    ) -> Result<Self, SceneDeltaStreamError> {
        let budget = max_bytes
            .checked_sub(SCOPED_SNAPSHOT_REPLY_FIXED)
            .ok_or(SceneDeltaStreamError::Length)?;
        let mut header = [0u8; 5];
        reader.read_exact(&mut header)?;
        if header != SCOPED_SNAPSHOT_REPLY_HEADER {
            return Err(scoped_error("unexpected scoped snapshot reply header"));
        }
        let session_id = read_u64(reader)?;
        let epoch = read_u64(reader)?;
        let payload = read_payload(reader, budget, 0)?;
        let update = SnapshotUpdate::decode_wire_payload(&payload, budget)?;
        if update.encode_wire()? != payload {
            return Err(scoped_error("non-canonical scoped snapshot reply payload"));
        }
        Ok(Self {
            session_id,
            epoch,
            update,
        })
    }
}

/// Unkeyed scoped prediction reply carrying session/epoch, ack/state ticks and
/// update.
#[derive(Debug)]
pub struct ScopedPredictionReply {
    pub session_id: u64,
    pub epoch: u64,
    pub applied_sequence: u64,
    pub applied_tick: u64,
    pub state_tick: u64,
    pub update: SnapshotUpdate<'static>,
}

impl ScopedPredictionReply {
    /// Writes the `VXSP\x04` scoped prediction reply, bounded by `max_bytes`.
    /// # Errors
    /// Rejects inconsistent ticks, invalid/oversized updates and I/O failures.
    pub fn write_frame(
        &self,
        writer: &mut impl Write,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        validate_prediction_ticks(
            self.applied_sequence,
            self.applied_tick,
            self.state_tick,
            &self.update,
        )?;
        let payload = self.update.encode_wire()?;
        if SCOPED_PREDICTION_REPLY_FIXED + payload.len() > max_bytes {
            return Err(SceneDeltaStreamError::Length);
        }
        writer.write_all(&SCOPED_PREDICTION_REPLY_HEADER)?;
        write_u64(writer, self.session_id)?;
        write_u64(writer, self.epoch)?;
        write_u64(writer, self.applied_sequence)?;
        write_u64(writer, self.applied_tick)?;
        write_u64(writer, self.state_tick)?;
        write_payload(writer, &payload)
    }

    /// Reads a `VXSP\x04` scoped prediction reply within `max_bytes`.
    /// # Errors
    /// Rejects malformed/non-canonical/inconsistent/oversized frames and I/O failures.
    pub fn read_frame(
        reader: &mut impl Read,
        max_bytes: usize,
    ) -> Result<Self, SceneDeltaStreamError> {
        let budget = max_bytes
            .checked_sub(SCOPED_PREDICTION_REPLY_FIXED)
            .ok_or(SceneDeltaStreamError::Length)?;
        let mut header = [0u8; 5];
        reader.read_exact(&mut header)?;
        if header != SCOPED_PREDICTION_REPLY_HEADER {
            return Err(scoped_error("unexpected scoped prediction reply header"));
        }
        let session_id = read_u64(reader)?;
        let epoch = read_u64(reader)?;
        let applied_sequence = read_u64(reader)?;
        let applied_tick = read_u64(reader)?;
        let state_tick = read_u64(reader)?;
        let payload = read_payload(reader, budget, 0)?;
        let update = SnapshotUpdate::decode_wire_payload(&payload, budget)?;
        if update.encode_wire()? != payload {
            return Err(scoped_error(
                "non-canonical scoped prediction reply payload",
            ));
        }
        validate_prediction_ticks(applied_sequence, applied_tick, state_tick, &update)?;
        Ok(Self {
            session_id,
            epoch,
            applied_sequence,
            applied_tick,
            state_tick,
            update,
        })
    }
}

/// Keyed scoped snapshot record carrying session/epoch in the authenticated
/// prefix (`VXSR\x08`).
#[derive(Debug)]
pub struct ScopedAuthenticatedSnapshotReply {
    pub session_id: u64,
    pub epoch: u64,
    pub nonce: u64,
    pub tag: [u8; 32],
    pub update: SnapshotUpdate<'static>,
}

impl ScopedAuthenticatedSnapshotReply {
    /// Writes the `VXSR\x08` scoped snapshot record, bounded by `max_bytes`.
    /// # Errors
    /// Rejects invalid/oversized updates and I/O failures.
    pub fn write_frame(
        &self,
        writer: &mut impl Write,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        let payload = self.update.encode_wire()?;
        if SCOPED_AUTH_SNAPSHOT_FIXED + payload.len() > max_bytes {
            return Err(SceneDeltaStreamError::Length);
        }
        let prefix = scoped_snapshot_prefix(self.session_id, self.epoch);
        writer.write_all(&SCOPED_AUTHENTICATED_SNAPSHOT_HEADER)?;
        writer.write_all(&prefix)?;
        write_u64(writer, self.nonce)?;
        writer.write_all(&self.tag)?;
        write_payload(writer, &payload)
    }

    /// Reads a `VXSR\x08` scoped snapshot record within `max_bytes`.
    /// # Errors
    /// Rejects malformed/non-canonical/oversized frames and I/O failures.
    pub fn read_frame(
        reader: &mut impl Read,
        max_bytes: usize,
    ) -> Result<Self, SceneDeltaStreamError> {
        let budget = max_bytes
            .checked_sub(SCOPED_AUTH_SNAPSHOT_FIXED)
            .ok_or(SceneDeltaStreamError::Length)?;
        let mut header = [0u8; 5];
        reader.read_exact(&mut header)?;
        if header != SCOPED_AUTHENTICATED_SNAPSHOT_HEADER {
            return Err(scoped_error(
                "unexpected scoped authenticated snapshot header",
            ));
        }
        let session_id = read_u64(reader)?;
        let epoch = read_u64(reader)?;
        let nonce = read_u64(reader)?;
        let mut tag = [0u8; 32];
        reader.read_exact(&mut tag)?;
        let payload = read_payload(reader, budget, 0)?;
        let update = SnapshotUpdate::decode_wire_payload(&payload, budget)?;
        if update.encode_wire()? != payload {
            return Err(scoped_error(
                "non-canonical scoped authenticated snapshot payload",
            ));
        }
        Ok(Self {
            session_id,
            epoch,
            nonce,
            tag,
            update,
        })
    }
}

/// Keyed scoped prediction record carrying session/epoch/ticks in the
/// authenticated prefix (`VXSR\x09`).
#[derive(Debug)]
pub struct ScopedAuthenticatedPredictionReply {
    pub session_id: u64,
    pub epoch: u64,
    pub applied_sequence: u64,
    pub applied_tick: u64,
    pub state_tick: u64,
    pub nonce: u64,
    pub tag: [u8; 32],
    pub update: SnapshotUpdate<'static>,
}

impl ScopedAuthenticatedPredictionReply {
    /// Writes the `VXSR\x09` scoped prediction record, bounded by `max_bytes`.
    /// # Errors
    /// Rejects inconsistent ticks, invalid/oversized updates and I/O failures.
    pub fn write_frame(
        &self,
        writer: &mut impl Write,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        validate_prediction_ticks(
            self.applied_sequence,
            self.applied_tick,
            self.state_tick,
            &self.update,
        )?;
        let payload = self.update.encode_wire()?;
        if SCOPED_AUTH_PREDICTION_FIXED + payload.len() > max_bytes {
            return Err(SceneDeltaStreamError::Length);
        }
        let prefix = scoped_prediction_prefix(
            self.session_id,
            self.epoch,
            self.applied_sequence,
            self.applied_tick,
            self.state_tick,
        );
        writer.write_all(&SCOPED_AUTHENTICATED_PREDICTION_HEADER)?;
        writer.write_all(&prefix)?;
        write_u64(writer, self.nonce)?;
        writer.write_all(&self.tag)?;
        write_payload(writer, &payload)
    }

    /// Reads a `VXSR\x09` scoped prediction record within `max_bytes`.
    /// # Errors
    /// Rejects malformed/non-canonical/inconsistent/oversized frames and I/O failures.
    pub fn read_frame(
        reader: &mut impl Read,
        max_bytes: usize,
    ) -> Result<Self, SceneDeltaStreamError> {
        let budget = max_bytes
            .checked_sub(SCOPED_AUTH_PREDICTION_FIXED)
            .ok_or(SceneDeltaStreamError::Length)?;
        let mut header = [0u8; 5];
        reader.read_exact(&mut header)?;
        if header != SCOPED_AUTHENTICATED_PREDICTION_HEADER {
            return Err(scoped_error(
                "unexpected scoped authenticated prediction header",
            ));
        }
        let session_id = read_u64(reader)?;
        let epoch = read_u64(reader)?;
        let applied_sequence = read_u64(reader)?;
        let applied_tick = read_u64(reader)?;
        let state_tick = read_u64(reader)?;
        let nonce = read_u64(reader)?;
        let mut tag = [0u8; 32];
        reader.read_exact(&mut tag)?;
        let payload = read_payload(reader, budget, 0)?;
        let update = SnapshotUpdate::decode_wire_payload(&payload, budget)?;
        if update.encode_wire()? != payload {
            return Err(scoped_error(
                "non-canonical scoped authenticated prediction payload",
            ));
        }
        validate_prediction_ticks(applied_sequence, applied_tick, state_tick, &update)?;
        Ok(Self {
            session_id,
            epoch,
            applied_sequence,
            applied_tick,
            state_tick,
            nonce,
            tag,
            update,
        })
    }
}

fn verify_scoped_snapshot_reply(
    key: &ReplicationKey,
    reply: &ScopedAuthenticatedSnapshotReply,
) -> bool {
    let Ok(payload) = reply.update.encode_wire() else {
        return false;
    };
    let prefix = scoped_snapshot_prefix(reply.session_id, reply.epoch);
    tags_equal(
        &key.scoped_record_tag(SCOPED_SNAPSHOT_TAG_DOMAIN, reply.nonce, &prefix, &payload),
        &reply.tag,
    )
}

fn verify_scoped_prediction_reply(
    key: &ReplicationKey,
    reply: &ScopedAuthenticatedPredictionReply,
) -> bool {
    let Ok(payload) = reply.update.encode_wire() else {
        return false;
    };
    let prefix = scoped_prediction_prefix(
        reply.session_id,
        reply.epoch,
        reply.applied_sequence,
        reply.applied_tick,
        reply.state_tick,
    );
    tags_equal(
        &key.scoped_record_tag(SCOPED_PREDICTION_TAG_DOMAIN, reply.nonce, &prefix, &payload),
        &reply.tag,
    )
}

impl ReplicationServer {
    fn scoped_update(
        &self,
        expected_session: Option<u64>,
        request: &ScopedRequest,
    ) -> Result<SnapshotUpdate<'static>, DocumentError> {
        let force_full = validate_scoped_request(self.epoch, expected_session, request)?;
        let baseline = if force_full {
            SnapshotBaseline::Full
        } else {
            request.baseline
        };
        self.reply(baseline)
    }

    /// Selects an epoch/session-aware snapshot reply. A request whose epoch is
    /// unknown (`0`) or older than [`Self::epoch`] is forced to a full snapshot;
    /// a future client epoch is rejected as stale.
    /// # Errors
    /// Rejects zero session ids, stale epochs, empty history and stream errors.
    pub fn reply_scoped(
        &self,
        request: &ScopedRequest,
    ) -> Result<SnapshotUpdate<'static>, DocumentError> {
        self.scoped_update(None, request)
    }

    /// Like [`Self::reply_scoped`] but binds the request to an expected session
    /// id, rejecting mismatched/wrong-session requests.
    /// # Errors
    /// Rejects session mismatches, zero sessions, stale epochs and empty history.
    pub fn reply_scoped_for_session(
        &self,
        expected_session: u64,
        request: &ScopedRequest,
    ) -> Result<SnapshotUpdate<'static>, DocumentError> {
        self.scoped_update(Some(expected_session), request)
    }

    fn scoped_prediction_reply(
        &self,
        expected_session: Option<u64>,
        request: &ScopedRequest,
        applied: (u64, u64),
    ) -> Result<ScopedPredictionReply, DocumentError> {
        let force_full = validate_scoped_request(self.epoch, expected_session, request)?;
        let baseline = if force_full {
            SnapshotBaseline::Full
        } else {
            request.baseline
        };
        let update = self.reply(baseline)?;
        let state_tick = match &update {
            SnapshotUpdate::Full(snapshot) => snapshot.tick,
            SnapshotUpdate::Delta(delta) => delta.target_tick,
            SnapshotUpdate::UpToDate => match request.baseline {
                SnapshotBaseline::Confirmed { tick, .. } if !force_full => tick,
                _ => {
                    return Err(DocumentError::Invalid(
                        "up-to-date prediction without confirmed baseline".into(),
                    ));
                }
            },
        };
        validate_prediction_ticks(applied.0, applied.1, state_tick, &update)?;
        Ok(ScopedPredictionReply {
            session_id: request.session_id,
            epoch: self.epoch,
            applied_sequence: applied.0,
            applied_tick: applied.1,
            state_tick,
            update,
        })
    }

    /// Builds an epoch/session-aware unkeyed prediction reply, echoing session,
    /// epoch and the supplied applied acknowledgement. Epoch mismatch forces a
    /// full update.
    /// # Errors
    /// Rejects session mismatches, stale epochs, inconsistent ticks, empty
    /// history and invalid updates.
    pub fn prediction_reply_scoped(
        &self,
        request: &ScopedRequest,
        applied: (u64, u64),
    ) -> Result<ScopedPredictionReply, DocumentError> {
        self.scoped_prediction_reply(None, request, applied)
    }

    /// Session-bound variant of [`Self::prediction_reply_scoped`].
    /// # Errors
    /// Rejects session mismatches, stale epochs, inconsistent ticks and empty history.
    pub fn prediction_reply_scoped_for_session(
        &self,
        expected_session: u64,
        request: &ScopedRequest,
        applied: (u64, u64),
    ) -> Result<ScopedPredictionReply, DocumentError> {
        self.scoped_prediction_reply(Some(expected_session), request, applied)
    }

    fn scoped_authenticated_snapshot(
        &self,
        expected_session: Option<u64>,
        request: &ScopedRequest,
        nonce: u64,
        key: &ReplicationKey,
    ) -> Result<ScopedAuthenticatedSnapshotReply, DocumentError> {
        let update = self.scoped_update(expected_session, request)?;
        let payload = update.encode_wire()?;
        let prefix = scoped_snapshot_prefix(request.session_id, self.epoch);
        let tag = key.scoped_record_tag(SCOPED_SNAPSHOT_TAG_DOMAIN, nonce, &prefix, &payload);
        Ok(ScopedAuthenticatedSnapshotReply {
            session_id: request.session_id,
            epoch: self.epoch,
            nonce,
            tag,
            update,
        })
    }

    /// Builds a keyed epoch/session-aware snapshot reply; the keyed tag covers
    /// the session id and epoch prefix. Epoch mismatch forces a full snapshot.
    /// # Errors
    /// Rejects session mismatches, stale epochs, empty history and invalid updates.
    pub fn reply_authenticated_scoped(
        &self,
        request: &ScopedRequest,
        nonce: u64,
        key: &ReplicationKey,
    ) -> Result<ScopedAuthenticatedSnapshotReply, DocumentError> {
        self.scoped_authenticated_snapshot(None, request, nonce, key)
    }

    /// Session-bound variant of [`Self::reply_authenticated_scoped`].
    /// # Errors
    /// Rejects session mismatches, stale epochs, empty history and invalid updates.
    pub fn reply_authenticated_scoped_for_session(
        &self,
        expected_session: u64,
        request: &ScopedRequest,
        nonce: u64,
        key: &ReplicationKey,
    ) -> Result<ScopedAuthenticatedSnapshotReply, DocumentError> {
        self.scoped_authenticated_snapshot(Some(expected_session), request, nonce, key)
    }

    fn scoped_authenticated_prediction(
        &self,
        expected_session: Option<u64>,
        request: &ScopedRequest,
        applied: (u64, u64),
        nonce: u64,
        key: &ReplicationKey,
    ) -> Result<ScopedAuthenticatedPredictionReply, DocumentError> {
        let reply = self.scoped_prediction_reply(expected_session, request, applied)?;
        let payload = reply.update.encode_wire()?;
        let prefix = scoped_prediction_prefix(
            reply.session_id,
            reply.epoch,
            reply.applied_sequence,
            reply.applied_tick,
            reply.state_tick,
        );
        let tag = key.scoped_record_tag(SCOPED_PREDICTION_TAG_DOMAIN, nonce, &prefix, &payload);
        Ok(ScopedAuthenticatedPredictionReply {
            session_id: reply.session_id,
            epoch: reply.epoch,
            applied_sequence: reply.applied_sequence,
            applied_tick: reply.applied_tick,
            state_tick: reply.state_tick,
            nonce,
            tag,
            update: reply.update,
        })
    }

    /// Builds a keyed epoch/session-aware prediction reply; the keyed tag covers
    /// session id, epoch, applied/state ticks and canonical update payload.
    /// # Errors
    /// Rejects session mismatches, stale epochs, inconsistent ticks and empty history.
    pub fn reply_authenticated_scoped_prediction(
        &self,
        request: &ScopedRequest,
        applied: (u64, u64),
        nonce: u64,
        key: &ReplicationKey,
    ) -> Result<ScopedAuthenticatedPredictionReply, DocumentError> {
        self.scoped_authenticated_prediction(None, request, applied, nonce, key)
    }

    /// Session-bound variant of [`Self::reply_authenticated_scoped_prediction`].
    /// # Errors
    /// Rejects session mismatches, stale epochs, inconsistent ticks and empty history.
    pub fn reply_authenticated_scoped_prediction_for_session(
        &self,
        expected_session: u64,
        request: &ScopedRequest,
        applied: (u64, u64),
        nonce: u64,
        key: &ReplicationKey,
    ) -> Result<ScopedAuthenticatedPredictionReply, DocumentError> {
        self.scoped_authenticated_prediction(Some(expected_session), request, applied, nonce, key)
    }

    /// Reads one scoped snapshot request (`VXSB\x02`) and writes its scoped
    /// reply (`VXSA\x02`). Legacy [`Self::serve_update`] remains unchanged.
    /// # Errors
    /// Rejects malformed/unsupported frames, session/epoch errors, empty history
    /// and stream failures.
    pub fn serve_scoped_update(
        &self,
        stream: &mut (impl Read + Write),
    ) -> Result<(), SceneDeltaStreamError> {
        self.serve_scoped_update_inner(None, stream)
    }

    /// Session-bound variant of [`Self::serve_scoped_update`]: rejects requests
    /// whose session id differs from `expected_session`.
    /// # Errors
    /// Rejects session mismatches, malformed/unsupported frames, stale epochs,
    /// empty history and stream failures.
    pub fn serve_scoped_update_for_session(
        &self,
        expected_session: u64,
        stream: &mut (impl Read + Write),
    ) -> Result<(), SceneDeltaStreamError> {
        self.serve_scoped_update_inner(Some(expected_session), stream)
    }

    fn serve_scoped_update_inner(
        &self,
        expected_session: Option<u64>,
        stream: &mut (impl Read + Write),
    ) -> Result<(), SceneDeltaStreamError> {
        let (kind, request) = ScopedRequest::read_entry(stream)?;
        if kind != ScopedRequestKind::Snapshot {
            return Err(scoped_error("expected scoped snapshot request"));
        }
        let update = self.scoped_update(expected_session, &request)?;
        ScopedSnapshotReply {
            session_id: request.session_id,
            epoch: self.epoch,
            update,
        }
        .write_frame(stream, self.max_bytes)
    }
}

impl ReplicationClient {
    /// Applies an epoch/session-aware snapshot reply after validating session
    /// id, epoch rules and update digest. A first reply or an epoch change must
    /// carry a valid full snapshot; stale server epochs and wrong sessions are
    /// rejected without changing confirmed state or the accepted epoch.
    /// # Errors
    /// Rejects session mismatches, stale/invalid epochs, epoch changes without
    /// a full snapshot and normal full/delta/up-to-date validation errors.
    pub fn accept_scoped(&mut self, reply: ScopedSnapshotReply) -> Result<(), DocumentError> {
        let changed = validate_scoped_reply(
            self.session_id,
            self.epoch,
            reply.session_id,
            reply.epoch,
            &reply.update,
        )?;
        if changed {
            let SnapshotUpdate::Full(snapshot) = &reply.update else {
                unreachable!("epoch changes are validated as full snapshots");
            };
            snapshot.validate_wire()?;
            self.confirmed = Some(snapshot.as_ref().clone());
            self.epoch = reply.epoch;
            Ok(())
        } else {
            self.accept(reply.update)
        }
    }

    /// Reads a scoped unkeyed snapshot reply and applies it through
    /// [`Self::accept_scoped`].
    /// # Errors
    /// Rejects framing/oversized frames and all scoped validation errors.
    pub fn accept_scoped_frame(
        &mut self,
        reader: &mut impl Read,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        self.accept_scoped(ScopedSnapshotReply::read_frame(reader, max_bytes)?)?;
        Ok(())
    }

    /// Applies a keyed scoped snapshot reply: verifies the tag over session/epoch
    /// and update, enforces session/epoch rules and increasing nonces, then commits.
    /// # Errors
    /// Rejects bad tags, session mismatches, stale epochs, epoch changes
    /// without a full snapshot, replay and normal update validation errors.
    pub fn accept_authenticated_scoped(
        &mut self,
        reply: ScopedAuthenticatedSnapshotReply,
        key: &ReplicationKey,
    ) -> Result<(), DocumentError> {
        if !verify_scoped_snapshot_reply(key, &reply) {
            return Err(DocumentError::Invalid(
                "replication authentication failed".into(),
            ));
        }
        let changed = validate_scoped_reply(
            self.session_id,
            self.epoch,
            reply.session_id,
            reply.epoch,
            &reply.update,
        )?;
        if self.last_nonce.is_some_and(|last| reply.nonce <= last) {
            return Err(DocumentError::Invalid("replication replay detected".into()));
        }
        if changed {
            let SnapshotUpdate::Full(snapshot) = &reply.update else {
                unreachable!("epoch changes are validated as full snapshots");
            };
            snapshot.validate_wire()?;
            self.confirmed = Some(snapshot.as_ref().clone());
            self.epoch = reply.epoch;
        } else {
            self.accept(reply.update)?;
        }
        self.last_nonce = Some(reply.nonce);
        Ok(())
    }

    /// Reads a keyed scoped snapshot record and applies it through
    /// [`Self::accept_authenticated_scoped`].
    /// # Errors
    /// Rejects framing/oversized frames and all scoped authentication/session/
    /// epoch/replay/update validation errors.
    pub fn accept_authenticated_scoped_frame(
        &mut self,
        reader: &mut impl Read,
        key: &ReplicationKey,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        self.accept_authenticated_scoped(
            ScopedAuthenticatedSnapshotReply::read_frame(reader, max_bytes)?,
            key,
        )?;
        Ok(())
    }

    /// Convenience for one scoped unkeyed snapshot exchange over a
    /// `Read + Write` stream.
    /// # Errors
    /// Propagates stream, framing, session/epoch and update validation errors.
    pub fn synchronize_scoped(
        &mut self,
        stream: &mut (impl Read + Write),
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        self.request_scoped().write_snapshot_request(stream)?;
        stream.flush()?;
        self.accept_scoped_frame(stream, max_bytes)
    }

    /// Convenience for one keyed scoped snapshot exchange over a
    /// `Read + Write` stream.
    /// # Errors
    /// Propagates stream, framing, authentication, session/epoch, replay and
    /// update validation errors.
    pub fn synchronize_authenticated_scoped(
        &mut self,
        stream: &mut (impl Read + Write),
        key: &ReplicationKey,
        max_bytes: usize,
    ) -> Result<(), SceneDeltaStreamError> {
        self.request_scoped().write_snapshot_request(stream)?;
        stream.flush()?;
        self.accept_authenticated_scoped_frame(stream, key, max_bytes)
    }
}

impl PredictionClient {
    /// Creates a fresh prediction client with a generated session id.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a prediction client with an explicit non-zero session id.
    /// # Errors
    /// Rejects zero session ids.
    pub fn with_session(session_id: u64) -> Result<Self, DocumentError> {
        if session_id == 0 {
            return Err(DocumentError::Invalid(
                "invalid replication session id".into(),
            ));
        }
        Ok(Self {
            session_id,
            ..Self::default()
        })
    }

    /// Current client session id.
    #[must_use]
    pub const fn session_id(&self) -> u64 {
        self.session_id
    }

    /// Last validated server epoch, or `0` before the first scoped full reply.
    #[must_use]
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Builds a scoped prediction request carrying this client's session,
    /// accepted epoch and current baseline.
    #[must_use]
    pub fn request_scoped(&self) -> ScopedRequest {
        ScopedRequest {
            session_id: self.session_id,
            epoch: self.epoch,
            baseline: self.baseline(),
        }
    }

    /// Applies a scoped prediction reply. Same-epoch replies use the normal
    /// acknowledgement/state monotonicity rules; an epoch change requires a
    /// valid full snapshot and resets confirmation, history and applied
    /// acknowledgement to the new epoch's values.
    /// # Errors
    /// Rejects session mismatches, stale epochs, epoch changes without a full
    /// snapshot and prediction tick/ack/baseline/digest/scene errors.
    pub fn accept_scoped_reply(
        &mut self,
        registry: &ComponentRegistry,
        capacity: usize,
        reply: ScopedPredictionReply,
    ) -> Result<Option<LoadedScene>, DocumentError> {
        validate_prediction_ticks(
            reply.applied_sequence,
            reply.applied_tick,
            reply.state_tick,
            &reply.update,
        )?;
        let changed = validate_scoped_reply(
            self.session_id,
            self.epoch,
            reply.session_id,
            reply.epoch,
            &reply.update,
        )?;
        if changed {
            let SnapshotUpdate::Full(snapshot) = &reply.update else {
                unreachable!("epoch changes are validated as full snapshots");
            };
            let tick = snapshot.tick;
            let state_crc32c = snapshot.state_crc32c;
            let scene =
                self.history
                    .apply_authoritative_update(registry, capacity, reply.update)?;
            self.confirmed = Some((tick, state_crc32c));
            self.applied = (reply.applied_sequence, reply.applied_tick);
            self.epoch = reply.epoch;
            Ok(scene)
        } else {
            self.apply_verified_reply(
                registry,
                capacity,
                PredictionUpdate {
                    applied_sequence: reply.applied_sequence,
                    applied_tick: reply.applied_tick,
                    state_tick: reply.state_tick,
                    update: reply.update,
                },
            )
        }
    }

    /// Reads a scoped prediction reply and applies it through
    /// [`Self::accept_scoped_reply`].
    /// # Errors
    /// Rejects framing/oversized frames and all scoped validation errors.
    pub fn accept_scoped_frame(
        &mut self,
        reader: &mut impl Read,
        max_bytes: usize,
        registry: &ComponentRegistry,
        capacity: usize,
    ) -> Result<Option<LoadedScene>, SceneDeltaStreamError> {
        let reply = ScopedPredictionReply::read_frame(reader, max_bytes)?;
        Ok(self.accept_scoped_reply(registry, capacity, reply)?)
    }

    /// Convenience for one scoped unkeyed prediction exchange over a
    /// `Read + Write` stream.
    /// # Errors
    /// Propagates stream, framing, session/epoch and prediction validation errors.
    pub fn synchronize_scoped(
        &mut self,
        stream: &mut (impl Read + Write),
        registry: &ComponentRegistry,
        capacity: usize,
        max_bytes: usize,
    ) -> Result<Option<LoadedScene>, SceneDeltaStreamError> {
        self.request_scoped().write_prediction_request(stream)?;
        stream.flush()?;
        self.accept_scoped_frame(stream, max_bytes, registry, capacity)
    }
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

    /// Authenticates and transactionally applies a decoded scoped prediction
    /// reply; the tag covers session, epoch, ticks and canonical payload.
    /// Session/epoch rules precede replay checking; epoch changes require a full
    /// snapshot and reset state only after staged load and watermark persistence.
    /// # Errors
    /// Rejects bad tags, session mismatches, stale epochs, epoch changes
    /// without a full snapshot, inconsistent ticks, replays, stale
    /// acknowledgements and scene load failures.
    pub fn accept_scoped_prediction(
        &mut self,
        reply: ScopedAuthenticatedPredictionReply,
        registry: &ComponentRegistry,
        capacity: usize,
    ) -> Result<Option<LoadedScene>, DocumentError> {
        if !verify_scoped_prediction_reply(&self.key, &reply) {
            return Err(DocumentError::Invalid(
                "replication authentication failed".into(),
            ));
        }
        validate_prediction_ticks(
            reply.applied_sequence,
            reply.applied_tick,
            reply.state_tick,
            &reply.update,
        )?;
        let _changed = validate_scoped_reply(
            self.client.session_id(),
            self.client.epoch(),
            reply.session_id,
            reply.epoch,
            &reply.update,
        )?;
        let nonce = reply.nonce;
        if self.watermark.last().is_some_and(|last| nonce <= last)
            || self
                .persistent
                .as_ref()
                .is_some_and(|persistent| persistent.last().is_some_and(|last| nonce <= last))
        {
            return Err(DocumentError::Invalid("replication replay detected".into()));
        }
        let mut staged = self.client.clone();
        let scoped_reply = ScopedPredictionReply {
            session_id: reply.session_id,
            epoch: reply.epoch,
            applied_sequence: reply.applied_sequence,
            applied_tick: reply.applied_tick,
            state_tick: reply.state_tick,
            update: reply.update,
        };
        let scene = staged.accept_scoped_reply(registry, capacity, scoped_reply)?;
        if let Some(persistent) = &mut self.persistent {
            persistent
                .accept(nonce)
                .map_err(|error| DocumentError::Invalid(error.to_string()))?;
        }
        self.watermark.accept(nonce)?;
        self.client = staged;
        Ok(scene)
    }

    /// Reads a keyed scoped prediction record and applies it through
    /// [`Self::accept_scoped_prediction`].
    /// # Errors
    /// Rejects framing/oversized frames and all scoped validation errors.
    pub fn accept_scoped_frame(
        &mut self,
        reader: &mut impl Read,
        max_bytes: usize,
        registry: &ComponentRegistry,
        capacity: usize,
    ) -> Result<Option<LoadedScene>, SceneDeltaStreamError> {
        let reply = ScopedAuthenticatedPredictionReply::read_frame(reader, max_bytes)?;
        Ok(self.accept_scoped_prediction(reply, registry, capacity)?)
    }

    /// Convenience for one scoped keyed prediction exchange over a `Read + Write` stream.
    /// # Errors
    /// Propagates stream, framing, scoped authentication/session/epoch/replay
    /// and prediction validation errors.
    pub fn synchronize_scoped_authenticated(
        &mut self,
        stream: &mut (impl Read + Write),
        registry: &ComponentRegistry,
        capacity: usize,
        max_bytes: usize,
    ) -> Result<Option<LoadedScene>, SceneDeltaStreamError> {
        self.request_scoped().write_prediction_request(stream)?;
        stream.flush()?;
        self.accept_scoped_frame(stream, max_bytes, registry, capacity)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ObjectId, SceneDocument, SceneObject, SceneSnapshotDelta};
    use std::collections::BTreeMap;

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
        for (tick, x) in [(1, 0.0), (2, 1.0), (3, 2.0)] {
            server
                .publish(TickSnapshot::from_document(tick, document(x)).unwrap())
                .unwrap();
        }
        server
    }

    #[test]
    fn full_delta_and_reconnect_paths_verify_state() {
        let server = server();
        let mut client = ReplicationClient::new();
        let full = server.reply(client.request()).unwrap();
        client.accept(full).unwrap();
        assert_eq!(client.confirmed().unwrap().tick, 3);
        assert_eq!(
            client.confirmed().unwrap().document.objects[0].translation[0],
            2.0
        );

        let mut older = ReplicationClient::new();
        let full = server.reply(older.request()).unwrap();
        older.accept(full).unwrap();
        older.confirmed = Some(TickSnapshot::from_document(2, document(1.0)).unwrap());
        let delta = server.reply(older.request()).unwrap();
        assert!(matches!(delta, SnapshotUpdate::Delta(_)));
        older.accept(delta).unwrap();
        assert_eq!(older.confirmed().unwrap().tick, 3);

        // A dropped reply is retried from the same confirmed baseline.
        let request = older.request();
        let lost = server.reply(request).unwrap();
        std::mem::drop(lost);
        let retried = server.reply(request).unwrap();
        older.accept(retried).unwrap();
        assert_eq!(older.confirmed().unwrap().tick, 3);

        // Divergent/unknown baselines fall back to a full snapshot.
        older.confirmed = Some(TickSnapshot::from_document(2, document(99.0)).unwrap());
        assert!(matches!(
            server.reply(older.request()).unwrap(),
            SnapshotUpdate::Full(_)
        ));

        // Reconnect discards local state and requests full again.
        older.reset();
        assert_eq!(older.request(), SnapshotBaseline::Full);
        older
            .accept(server.reply(older.request()).unwrap())
            .unwrap();
        assert_eq!(older.confirmed().unwrap().tick, 3);
    }

    #[test]
    fn stale_delta_and_empty_server_are_rejected() {
        let server = server();
        let mut client = ReplicationClient::new();
        let full = server.reply(client.request()).unwrap();
        client.accept(full).unwrap();
        let delta = SceneSnapshotDelta::diff(
            &TickSnapshot::from_document(1, document(0.0)).unwrap(),
            &TickSnapshot::from_document(2, document(1.0)).unwrap(),
        );
        assert!(client.accept(SnapshotUpdate::Delta(delta)).is_err());
        let empty = ReplicationServer::new(1, 1024);
        assert!(empty.reply(SnapshotBaseline::Full).is_err());
    }

    #[test]
    fn same_tick_divergent_full_and_older_full_are_rejected() {
        let mut client = ReplicationClient::new();
        let confirmed = TickSnapshot::from_document(3, document(2.0)).unwrap();
        client
            .accept(SnapshotUpdate::Full(std::borrow::Cow::Borrowed(&confirmed)))
            .unwrap();
        // A duplicate of the same authoritative tick is idempotent.
        client
            .accept(SnapshotUpdate::Full(std::borrow::Cow::Borrowed(&confirmed)))
            .unwrap();
        assert_eq!(client.confirmed(), Some(&confirmed));

        let older = TickSnapshot::from_document(2, document(1.0)).unwrap();
        let error = client
            .accept(SnapshotUpdate::Full(std::borrow::Cow::Borrowed(&older)))
            .unwrap_err();
        assert!(error.to_string().contains("stale full snapshot"));

        // A delayed/foreign full snapshot for the same tick must not replace the
        // already-confirmed authoritative state.
        let divergent = TickSnapshot::from_document(3, document(99.0)).unwrap();
        let error = client
            .accept(SnapshotUpdate::Full(std::borrow::Cow::Borrowed(&divergent)))
            .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("authoritative state changed within a confirmed tick"),
            "unexpected error: {error}"
        );
        assert_eq!(client.confirmed(), Some(&confirmed));

        // Reconnect (reset) deliberately drops the baseline and accepts the new
        // authority's full state.
        client.reset();
        client
            .accept(SnapshotUpdate::Full(std::borrow::Cow::Owned(divergent)))
            .unwrap();
        assert_eq!(client.confirmed().unwrap().tick, 3);
    }

    #[test]
    fn wasm_counter_fallback_values_are_nonzero_and_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for counter in 1..=1024 {
            let value = wasm_counter_fallback(counter);
            assert_ne!(value, 0);
            assert!(seen.insert(value), "duplicate fallback for {counter}");
        }
        assert_ne!(wasm_counter_fallback(0), 0);
    }
}
