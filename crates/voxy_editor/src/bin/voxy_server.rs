//! Headless project simulation with a loopback or mutually authenticated endpoint.
//!
//! Replication wire: scoped v2 requests (`VXSB\x02` snapshot / `VXSP\x03`
//! prediction) carry a client session id and the client's last accepted server
//! epoch (`0` = unknown/first contact); replies echo both in `VXSA\x02`/
//! `VXSP\x04` (unkeyed) or `VXSR\x08`/`VXSR\x09` (keyed). Unknown/older
//! request epochs force a full snapshot, future client epochs and zero
//! sessions are rejected. Scoped command requests (`VXSC\x02` character,
//! `VXSG\x02` checkpoint, `VXSI\x03` unsequenced input, `VXSI\x04` sequenced
//! input, `VXSP\x05` applied input) accept epoch 0 or an older epoch and reply
//! with the current server epoch, using scoped unkeyed frames or keyed
//! `VXSR\x0a`..`VXSR\x0e` records covering session, epoch, family fields and
//! canonical/exact payloads.
//!
//! Legacy v1 frames (`VXSB\x01`, `VXSP\x02`, ...) carry no session/epoch and
//! are rejected by default; pass `--allow-legacy-v1` or set
//! `VOXY_SERVER_ALLOW_LEGACY_V1=1` to opt into legacy v1 compatibility.
//!
//! Session binding: `--session`/`VOXY_SERVER_SESSION` explicitly binds scoped
//! requests to one session id. Without it, TLS sessions default to the session
//! token derived from the authenticated leaf client certificate; pass
//! `--no-session-binding`/`VOXY_SERVER_NO_SESSION_BINDING=1` to opt out. For
//! loopback transports there is no client certificate identity, so binding
//! remains explicit `--session` only.
//!
//! Server epoch: `--epoch` overrides `VOXY_SERVER_EPOCH`; otherwise keyed
//! servers use the base of the reserved durable nonce block (advances across
//! restarts/clock rollback via `auth.nonce`), unkeyed TLS servers persist a
//! monotonic default in `SERVER_DIRECTORY/auth.epoch`, and loopback unkeyed
//! servers use wall-clock nanoseconds (not persisted; pass `--epoch` for stable
//! deployment). Keyed nonce, client watermark and client/server epoch files
//! carry a `.anchor` companion with a generation/keyed tag: primary-only
//! rollback, companion/primary deletion, tamper and torn writes fail closed
//! (unlocked loads boundedly retry transient torn-pair gaps). Restoring both
//! files to an older consistent pair (full-pair rollback) and removing every
//! trusted state file are inherent limits without an external monotonic anchor:
//! older nonces/epochs can be replayed after a full-pair rollback, and full
//! deletion is indistinguishable from fresh state.
//!
//! Identity mode (`--identities FILE` / `VOXY_SERVER_IDENTITIES`, also
//! `--identities` works with loopback) replaces shared-key/legacy dispatch with
//! named per-client identities: strict JSON roles/capabilities/keys/certificate
//! fingerprints, versioned `VXID\x01` requests, keyed `VXIR\x01` replies
//! binding identity/role/generation/nonce, per-command authorization before any
//! input/checkpoint/state mutation, hot reload with fail-closed malformed
//! handling, session invalidation on revocation/role change and audit counters
//! in `<identities>.audit.json`. Without `--identities`, all existing
//! legacy/scoped behavior is unchanged.
#[path = "voxy_server/checkpoint.rs"]
mod checkpoint;
#[cfg(feature = "remote-sessions")]
#[path = "voxy_server/identity.rs"]
mod identity;
#[cfg(feature = "remote-sessions")]
#[path = "voxy_server/remote.rs"]
mod remote;
#[path = "voxy_server/socket.rs"]
mod socket;
#[cfg(feature = "remote-sessions")]
#[path = "voxy_server/tls.rs"]
mod tls;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
use std::borrow::Cow;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};
use voxy_editor::{
    CharacterReplicationSnapshot, GameHost, HeadlessGame, editor_component_registry,
};
#[cfg(feature = "remote-sessions")]
use voxy_scene::IdentityAuthority;
use voxy_scene::{
    AuthenticatedRecordKind, AuthenticatedReply, PersistentClientEpoch, PredictionUpdate,
    ReplicationKey, SCOPED_APPLIED_INPUT_REPLY_HEADER, SCOPED_APPLIED_INPUT_REQUEST_HEADER,
    SCOPED_CHARACTER_REQUEST_HEADER, SCOPED_CHECKPOINT_REQUEST_HEADER,
    SCOPED_PREDICTION_REQUEST_HEADER, SCOPED_SEQUENCED_INPUT_ACK_HEADER,
    SCOPED_SEQUENCED_INPUT_REQUEST_HEADER, SCOPED_SNAPSHOT_REQUEST_HEADER,
    SCOPED_UNSEQUENCED_INPUT_ACK_HEADER, SCOPED_UNSEQUENCED_INPUT_REQUEST_HEADER,
    SERVER_NONCE_BLOCK, ScopedCommandRequest, ScopedPredictionReply, ScopedRecord, ScopedRequest,
    ScopedRequestKind, ScopedSnapshotReply, ServerNonceCounter, SnapshotBaseline,
    SnapshotRollbackBuffer, SnapshotUpdate, TickSnapshot, sign_scoped_prediction_reply,
    sign_scoped_snapshot_reply, write_authenticated_record, write_scoped_record,
};
use winit::keyboard::KeyCode;

const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;
const MAX_CONCURRENT_REQUESTS: usize = 8;
const HISTORY_TICKS: usize = 120;
const STEP_SECONDS: f64 = 1.0 / 60.0;
const INPUT_HEADER: [u8; 5] = *b"VXSI\x01";
const SEQUENCED_INPUT_HEADER: [u8; 5] = *b"VXSI\x02";
const APPLIED_INPUT_HEADER: [u8; 5] = *b"VXSP\x01";
const INPUT_QUEUE_CAPACITY: usize = 32;
const SERVER_EPOCH_ENV: &str = "VOXY_SERVER_EPOCH";
const SERVER_SESSION_ENV: &str = "VOXY_SERVER_SESSION";
#[cfg(feature = "remote-sessions")]
const SERVER_LEGACY_V1_ENV: &str = "VOXY_SERVER_ALLOW_LEGACY_V1";
#[cfg(feature = "remote-sessions")]
const SERVER_NO_SESSION_BINDING_ENV: &str = "VOXY_SERVER_NO_SESSION_BINDING";
#[cfg(feature = "remote-sessions")]
const SERVER_IDENTITIES_ENV: &str = "VOXY_SERVER_IDENTITIES";
#[cfg(feature = "remote-sessions")]
const TLS_AUTH_NONCE_FILE: &str = "auth.nonce";
const USAGE: &str = "usage: voxy_server PROJECT.vpak IP:PORT [--local-input] [--epoch EPOCH] [--session ID] [--auth-key KEY_FILE] [--allow-legacy-v1] [--no-session-binding] [--identities FILE] | --tls SERVER_DIRECTORY (optional SERVER_DIRECTORY/auth.key); --epoch/VOXY_SERVER_EPOCH sets the instance epoch (default: persisted nonce block base when keyed, persisted SERVER_DIRECTORY/auth.epoch when unkeyed TLS, wall-clock otherwise); --session/VOXY_SERVER_SESSION explicitly binds scoped requests to one session id, otherwise TLS sessions bind to the client certificate identity unless --no-session-binding/VOXY_SERVER_NO_SESSION_BINDING=1; legacy v1 frames are rejected unless --allow-legacy-v1/VOXY_SERVER_ALLOW_LEGACY_V1=1; keyed sessions persist nonce high-water in SERVER_DIRECTORY/auth.nonce or <KEY_FILE>.nonce with a sibling .anchor companion (as do auth.epoch and client auth.watermark); --identities/VOXY_SERVER_IDENTITIES enables named per-client identity/role/capability authorization with strict config validation, hot reload/revocation and audit counters";

struct LocalInput {
    commands: SyncSender<InputCommand>,
    last: Mutex<Option<(u64, KeyCode)>>,
}

struct PublishedState {
    snapshots: SnapshotRollbackBuffer,
    tick: u64,
    applied: (u64, u64),
    character: Option<Arc<CharacterReplicationSnapshot>>,
}

fn capture(
    game: &HeadlessGame,
    local_input: bool,
) -> Result<(TickSnapshot, Option<Arc<CharacterReplicationSnapshot>>)> {
    if local_input {
        let character = game.character_replication_snapshot()?;
        Ok((character.scene.clone(), Some(Arc::new(character))))
    } else {
        Ok((game.replication_snapshot()?, None))
    }
}

struct InputCommand {
    key: KeyCode,
    sequence: Option<u64>,
}

impl LocalInput {
    fn accept(&self, sequence: u64, key: KeyCode) -> Result<u64> {
        let mut last = self
            .last
            .lock()
            .map_err(|_| "input sequence lock poisoned")?;
        let accepted = last.map_or(0, |(sequence, _)| sequence);
        if sequence == 0 {
            return Err("input sequence must start at one".into());
        }
        if sequence <= accepted {
            if let Some((previous, previous_key)) = *last
                && sequence == previous
                && key != previous_key
            {
                return Err("input retry changed the accepted command".into());
            }
            return Ok(accepted);
        }
        if accepted.checked_add(1) != Some(sequence) {
            return Err("input sequence gap".into());
        }
        self.commands
            .try_send(InputCommand {
                key,
                sequence: Some(sequence),
            })
            .map_err(|error| error.to_string())?;
        *last = Some((sequence, key));
        Ok(sequence)
    }
}

fn input_key(command: u8) -> io::Result<KeyCode> {
    match command {
        0 => Ok(KeyCode::ArrowLeft),
        1 => Ok(KeyCode::ArrowRight),
        2 => Ok(KeyCode::Space),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unknown game input",
        )),
    }
}

enum Transport {
    Loopback,
    #[cfg(feature = "remote-sessions")]
    Secure(tls::Server),
}

enum NonceSource {
    #[cfg(test)]
    InMemory {
        next: u64,
    },
    Persistent(ServerNonceCounter),
}

struct Auth {
    key: ReplicationKey,
    nonce: Mutex<NonceSource>,
}

/// Seeds a fresh nonce high-water from wall-clock UNIX nanoseconds, clamped to
/// at least one. Production uses it as the minimum base for a durable block
/// reservation ([`Auth::load`]); the in-memory test constructor is for focused
/// tests.
fn initial_nonce() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |elapsed| {
            u64::try_from(elapsed.as_nanos())
                .unwrap_or(u64::MAX - 1)
                .max(1)
        })
}

impl Auth {
    /// In-memory, non-persistent authentication used by focused unit tests.
    #[cfg(test)]
    fn new(key: ReplicationKey) -> Self {
        Self {
            key,
            nonce: Mutex::new(NonceSource::InMemory {
                next: initial_nonce(),
            }),
        }
    }

    /// Loads the durable server nonce high-water, reserves a block of
    /// [`SERVER_NONCE_BLOCK`] nonces above the later of the current wall clock
    /// and the stored high-water, and atomically persists the reservation.
    fn load(key: ReplicationKey, path: &Path) -> Result<Self> {
        Self::load_with(key, path, initial_nonce(), SERVER_NONCE_BLOCK)
    }

    fn load_with(
        key: ReplicationKey,
        path: &Path,
        wall_clock_seed: u64,
        block_size: u64,
    ) -> Result<Self> {
        let counter = ServerNonceCounter::load_or_reserve(path, &key, wall_clock_seed, block_size)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            key,
            nonce: Mutex::new(NonceSource::Persistent(counter)),
        })
    }

    fn next_nonce(&self) -> Result<u64> {
        let mut source = self
            .nonce
            .lock()
            .map_err(|_| "replication nonce lock poisoned")?;
        match &mut *source {
            #[cfg(test)]
            NonceSource::InMemory { next } => {
                if next.checked_add(1).is_none() {
                    return Err("replication nonce space exhausted".into());
                }
                let value = *next;
                *next = value + 1;
                Ok(value)
            }
            NonceSource::Persistent(counter) => Ok(counter.next_nonce()?),
        }
    }

    /// Default server-instance epoch for keyed sessions: the base of the
    /// durable nonce block just reserved, so restarts and clock rollbacks
    /// advance the epoch instead of regressing it. Callers needing a stable
    /// epoch across restarts should pass `--epoch`/`VOXY_SERVER_EPOCH`.
    fn epoch_seed(&self) -> Result<u64> {
        let source = self
            .nonce
            .lock()
            .map_err(|_| "replication nonce lock poisoned")?;
        Ok(match &*source {
            #[cfg(test)]
            NonceSource::InMemory { next } => *next,
            NonceSource::Persistent(counter) => counter.reserved_block().base,
        }
        .max(1))
    }

    fn sign(&self, update: SnapshotUpdate<'_>) -> Result<AuthenticatedReply> {
        let nonce = self.next_nonce()?;
        Ok(self.key.sign(nonce, update)?)
    }
}

struct Endpoint {
    state: Arc<RwLock<PublishedState>>,
    input: Option<LocalInput>,
    transport: Transport,
    auth: Option<Auth>,
    epoch: u64,
    expected_session: Option<u64>,
    allow_legacy_v1: bool,
    no_session_binding: bool,
    #[cfg(feature = "remote-sessions")]
    checkpoints: SyncSender<checkpoint::Request>,
    #[cfg(feature = "remote-sessions")]
    identities: Option<Arc<IdentityAuthority>>,
}

impl Endpoint {
    fn reply(&self, connection: TcpStream) -> Result<()> {
        let socket = socket::Socket::new(connection);
        match &self.transport {
            Transport::Loopback => {
                #[cfg(feature = "remote-sessions")]
                if let Some(authority) = &self.identities {
                    return identity::serve(
                        socket,
                        &self.state,
                        self.input.as_ref(),
                        Some(&self.checkpoints),
                        authority.as_ref(),
                        None,
                    );
                }
                dispatch(
                    socket,
                    &self.state,
                    self.input.as_ref(),
                    self.auth.as_ref(),
                    None,
                    self.epoch,
                    self.expected_session,
                    self.allow_legacy_v1,
                )?;
            }
            #[cfg(feature = "remote-sessions")]
            Transport::Secure(server) => {
                let (mut connection, role, identity_session, peer_fingerprint) =
                    server.accept(socket)?;
                if let Some(authority) = &self.identities {
                    identity::serve(
                        &mut connection,
                        &self.state,
                        self.input.as_ref(),
                        Some(&self.checkpoints),
                        authority.as_ref(),
                        Some(&peer_fingerprint),
                    )?;
                    connection.conn.send_close_notify();
                    connection.flush()?;
                    return Ok(());
                }
                let control = role == tls::Role::Controller;
                let input = self.input.as_ref().filter(|_| control);
                let checkpoints = control.then_some(&self.checkpoints);
                let expected_session = self
                    .expected_session
                    .or_else(|| (!self.no_session_binding).then_some(identity_session));
                dispatch(
                    &mut connection,
                    &self.state,
                    input,
                    self.auth.as_ref(),
                    checkpoints,
                    self.epoch,
                    expected_session,
                    self.allow_legacy_v1,
                )?;
                connection.conn.send_close_notify();
                connection.flush()?;
            }
        }
        Ok(())
    }
}

fn write_character(
    connection: &mut impl Write,
    state: &RwLock<PublishedState>,
    auth: Option<&Auth>,
) -> Result<()> {
    let (character, (sequence, applied_tick)) = {
        let state = state.read().map_err(|_| "snapshot state lock poisoned")?;
        let character = Arc::clone(
            state
                .character
                .as_ref()
                .ok_or("character snapshot unavailable")?,
        );
        (character, state.applied)
    };
    if let Some(auth) = auth {
        character.write_authenticated_frame(
            connection,
            sequence,
            applied_tick,
            auth.next_nonce()?,
            &auth.key,
            MAX_SNAPSHOT_BYTES,
        )?;
    } else {
        connection.write_all(&CharacterReplicationSnapshot::HEADER)?;
        connection.write_all(&sequence.to_be_bytes())?;
        connection.write_all(&applied_tick.to_be_bytes())?;
        character.write_frame(connection, MAX_SNAPSHOT_BYTES)?;
    }
    Ok(())
}

fn write_character_scoped(
    connection: &mut impl Write,
    state: &RwLock<PublishedState>,
    auth: Option<&Auth>,
    scope: &ScopedCommandRequest,
    epoch: u64,
) -> Result<()> {
    let (character, (sequence, applied_tick)) = {
        let state = state.read().map_err(|_| "snapshot state lock poisoned")?;
        let character = Arc::clone(
            state
                .character
                .as_ref()
                .ok_or("character snapshot unavailable")?,
        );
        (character, state.applied)
    };
    if let Some(auth) = auth {
        character.write_scoped_authenticated_frame(
            connection,
            scope.session_id,
            epoch,
            sequence,
            applied_tick,
            auth.next_nonce()?,
            &auth.key,
            MAX_SNAPSHOT_BYTES,
        )?;
    } else {
        character.write_scoped_frame(
            connection,
            scope.session_id,
            epoch,
            sequence,
            applied_tick,
            MAX_SNAPSHOT_BYTES,
        )?;
    }
    Ok(())
}

fn validate_scoped_scope(
    scope: &ScopedCommandRequest,
    epoch: u64,
    expected_session: Option<u64>,
) -> Result<()> {
    if scope.session_id == 0 {
        return Err("invalid replication session id".into());
    }
    if let Some(expected) = expected_session
        && expected != scope.session_id
    {
        return Err("replication session mismatch".into());
    }
    if scope.epoch > epoch {
        return Err("stale server epoch".into());
    }
    Ok(())
}

fn validate_scoped_request(
    request: &ScopedRequest,
    epoch: u64,
    expected_session: Option<u64>,
) -> Result<bool> {
    validate_scoped_scope(
        &ScopedCommandRequest {
            session_id: request.session_id,
            epoch: request.epoch,
        },
        epoch,
        expected_session,
    )?;
    Ok(request.epoch != epoch)
}

fn write_scoped_unsequenced_ack(
    connection: &mut impl Write,
    auth: Option<&Auth>,
    scope: &ScopedCommandRequest,
    epoch: u64,
) -> Result<()> {
    if let Some(auth) = auth {
        write_scoped_record(
            connection,
            ScopedRecord {
                kind: AuthenticatedRecordKind::ScopedUnsequencedInputAck,
                session_id: scope.session_id,
                epoch,
                family_prefix: &[],
                payload: &[],
            },
            auth.next_nonce()?,
            &auth.key,
            MAX_SNAPSHOT_BYTES,
        )?;
    } else {
        connection.write_all(&SCOPED_UNSEQUENCED_INPUT_ACK_HEADER)?;
        connection.write_all(&scope.session_id.to_be_bytes())?;
        connection.write_all(&epoch.to_be_bytes())?;
    }
    Ok(())
}

fn write_scoped_input_ack(
    connection: &mut impl Write,
    auth: Option<&Auth>,
    scope: &ScopedCommandRequest,
    epoch: u64,
    accepted: u64,
) -> Result<()> {
    if let Some(auth) = auth {
        write_scoped_record(
            connection,
            ScopedRecord {
                kind: AuthenticatedRecordKind::ScopedInputAck,
                session_id: scope.session_id,
                epoch,
                family_prefix: &accepted.to_be_bytes(),
                payload: &[],
            },
            auth.next_nonce()?,
            &auth.key,
            MAX_SNAPSHOT_BYTES,
        )?;
    } else {
        connection.write_all(&SCOPED_SEQUENCED_INPUT_ACK_HEADER)?;
        connection.write_all(&scope.session_id.to_be_bytes())?;
        connection.write_all(&epoch.to_be_bytes())?;
        connection.write_all(&accepted.to_be_bytes())?;
    }
    Ok(())
}

fn write_scoped_applied_input(
    connection: &mut impl Write,
    auth: Option<&Auth>,
    scope: &ScopedCommandRequest,
    epoch: u64,
    applied: (u64, u64),
) -> Result<()> {
    if let Some(auth) = auth {
        let mut family = [0u8; 16];
        family[..8].copy_from_slice(&applied.0.to_be_bytes());
        family[8..].copy_from_slice(&applied.1.to_be_bytes());
        write_scoped_record(
            connection,
            ScopedRecord {
                kind: AuthenticatedRecordKind::ScopedAppliedInput,
                session_id: scope.session_id,
                epoch,
                family_prefix: &family,
                payload: &[],
            },
            auth.next_nonce()?,
            &auth.key,
            MAX_SNAPSHOT_BYTES,
        )?;
    } else {
        connection.write_all(&SCOPED_APPLIED_INPUT_REPLY_HEADER)?;
        connection.write_all(&scope.session_id.to_be_bytes())?;
        connection.write_all(&epoch.to_be_bytes())?;
        connection.write_all(&applied.0.to_be_bytes())?;
        connection.write_all(&applied.1.to_be_bytes())?;
    }
    Ok(())
}

fn select_authoritative_update(
    state: &RwLock<PublishedState>,
    baseline: SnapshotBaseline,
) -> Result<(SnapshotUpdate<'static>, u64, (u64, u64))> {
    let confirmed = match baseline {
        SnapshotBaseline::Full => None,
        SnapshotBaseline::Confirmed { tick, state_crc32c } => Some((tick, state_crc32c)),
    };
    let state = state.read().map_err(|_| "snapshot state lock poisoned")?;
    let update = match state
        .snapshots
        .update_for_confirmed(confirmed)
        .ok_or("snapshot history is empty")?
    {
        SnapshotUpdate::Full(snapshot) => SnapshotUpdate::Full(Cow::Owned(snapshot.into_owned())),
        SnapshotUpdate::Delta(delta) => SnapshotUpdate::Delta(delta),
        SnapshotUpdate::UpToDate => SnapshotUpdate::UpToDate,
    };
    Ok((update, state.tick, state.applied))
}

#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "single request dispatch covers scoped/legacy input, checkpoint and snapshot protocols"
)]
fn dispatch(
    mut connection: impl Read + Write,
    state: &RwLock<PublishedState>,
    local_input: Option<&LocalInput>,
    auth: Option<&Auth>,
    checkpoints: Option<&SyncSender<checkpoint::Request>>,
    epoch: u64,
    expected_session: Option<u64>,
    allow_legacy_v1: bool,
) -> Result<()> {
    let mut header = [0; 5];
    connection.read_exact(&mut header)?;
    let scoped = [
        SCOPED_CHECKPOINT_REQUEST_HEADER,
        SCOPED_UNSEQUENCED_INPUT_REQUEST_HEADER,
        SCOPED_SEQUENCED_INPUT_REQUEST_HEADER,
        SCOPED_APPLIED_INPUT_REQUEST_HEADER,
        SCOPED_CHARACTER_REQUEST_HEADER,
        SCOPED_SNAPSHOT_REQUEST_HEADER,
        SCOPED_PREDICTION_REQUEST_HEADER,
    ]
    .contains(&header);
    if !scoped && !allow_legacy_v1 {
        return Err(
            "legacy v1 replication is disabled by default; use scoped epoch/session requests or enable --allow-legacy-v1"
                .into(),
        );
    }
    if header == checkpoint::HEADER {
        return checkpoint::write_reply(
            &mut connection,
            checkpoints.ok_or("game checkpoint requires controller access")?,
            auth,
        );
    }
    if header == INPUT_HEADER {
        if checkpoints.is_some() {
            return Err("network input requires a sequence number".into());
        }
        let input = local_input.ok_or("local input is disabled")?;
        let mut command = [0; 1];
        connection.read_exact(&mut command)?;
        input
            .commands
            .try_send(InputCommand {
                key: input_key(command[0])?,
                sequence: None,
            })
            .map_err(|error| error.to_string())?;
        if let Some(auth) = auth {
            write_authenticated_record(
                &mut connection,
                AuthenticatedRecordKind::UnsequencedInputAck,
                &[],
                auth.next_nonce()?,
                &[],
                &auth.key,
                MAX_SNAPSHOT_BYTES,
            )?;
        } else {
            connection.write_all(&INPUT_HEADER)?;
        }
        return Ok(());
    }
    if header == SEQUENCED_INPUT_HEADER {
        let input = local_input.ok_or("local input is disabled")?;
        let mut sequence = [0; 8];
        let mut command = [0; 1];
        connection.read_exact(&mut sequence)?;
        connection.read_exact(&mut command)?;
        let accepted = input.accept(u64::from_be_bytes(sequence), input_key(command[0])?)?;
        if let Some(auth) = auth {
            write_authenticated_record(
                &mut connection,
                AuthenticatedRecordKind::InputAck,
                &accepted.to_be_bytes(),
                auth.next_nonce()?,
                &[],
                &auth.key,
                MAX_SNAPSHOT_BYTES,
            )?;
        } else {
            connection.write_all(&SEQUENCED_INPUT_HEADER)?;
            connection.write_all(&accepted.to_be_bytes())?;
        }
        return Ok(());
    }
    if header == APPLIED_INPUT_HEADER {
        local_input.ok_or("local input is disabled")?;
        let (sequence, tick) = state
            .read()
            .map_err(|_| "snapshot state lock poisoned")?
            .applied;
        if let Some(auth) = auth {
            let mut prefix = [0; 16];
            prefix[..8].copy_from_slice(&sequence.to_be_bytes());
            prefix[8..].copy_from_slice(&tick.to_be_bytes());
            write_authenticated_record(
                &mut connection,
                AuthenticatedRecordKind::AppliedInput,
                &prefix,
                auth.next_nonce()?,
                &[],
                &auth.key,
                MAX_SNAPSHOT_BYTES,
            )?;
        } else {
            connection.write_all(&APPLIED_INPUT_HEADER)?;
            connection.write_all(&sequence.to_be_bytes())?;
            connection.write_all(&tick.to_be_bytes())?;
        }
        return Ok(());
    }
    if header == CharacterReplicationSnapshot::HEADER {
        local_input.ok_or("local input is disabled")?;
        return write_character(&mut connection, state, auth);
    }
    if header == SCOPED_CHECKPOINT_REQUEST_HEADER {
        let scope = ScopedCommandRequest::read(&mut connection)?;
        validate_scoped_scope(&scope, epoch, expected_session)?;
        return checkpoint::write_scoped_reply(
            &mut connection,
            checkpoints.ok_or("game checkpoint requires controller access")?,
            auth,
            scope.session_id,
            epoch,
        );
    }
    if header == SCOPED_UNSEQUENCED_INPUT_REQUEST_HEADER {
        if checkpoints.is_some() {
            return Err("network input requires a sequence number".into());
        }
        let scope = ScopedCommandRequest::read(&mut connection)?;
        validate_scoped_scope(&scope, epoch, expected_session)?;
        let input = local_input.ok_or("local input is disabled")?;
        let mut command = [0; 1];
        connection.read_exact(&mut command)?;
        input
            .commands
            .try_send(InputCommand {
                key: input_key(command[0])?,
                sequence: None,
            })
            .map_err(|error| error.to_string())?;
        return write_scoped_unsequenced_ack(&mut connection, auth, &scope, epoch);
    }
    if header == SCOPED_SEQUENCED_INPUT_REQUEST_HEADER {
        let scope = ScopedCommandRequest::read(&mut connection)?;
        validate_scoped_scope(&scope, epoch, expected_session)?;
        let input = local_input.ok_or("local input is disabled")?;
        let mut sequence = [0; 8];
        let mut command = [0; 1];
        connection.read_exact(&mut sequence)?;
        connection.read_exact(&mut command)?;
        let accepted = input.accept(u64::from_be_bytes(sequence), input_key(command[0])?)?;
        return write_scoped_input_ack(&mut connection, auth, &scope, epoch, accepted);
    }
    if header == SCOPED_APPLIED_INPUT_REQUEST_HEADER {
        let scope = ScopedCommandRequest::read(&mut connection)?;
        validate_scoped_scope(&scope, epoch, expected_session)?;
        local_input.ok_or("local input is disabled")?;
        let applied = state
            .read()
            .map_err(|_| "snapshot state lock poisoned")?
            .applied;
        return write_scoped_applied_input(&mut connection, auth, &scope, epoch, applied);
    }
    if header == SCOPED_CHARACTER_REQUEST_HEADER {
        let scope = ScopedCommandRequest::read(&mut connection)?;
        validate_scoped_scope(&scope, epoch, expected_session)?;
        local_input.ok_or("local input is disabled")?;
        return write_character_scoped(&mut connection, state, auth, &scope, epoch);
    }
    if header == SCOPED_SNAPSHOT_REQUEST_HEADER || header == SCOPED_PREDICTION_REQUEST_HEADER {
        let prediction = header == SCOPED_PREDICTION_REQUEST_HEADER;
        let kind = if prediction {
            ScopedRequestKind::Prediction
        } else {
            ScopedRequestKind::Snapshot
        };
        let request = ScopedRequest::read_body(kind, &mut connection)?;
        if prediction {
            local_input.ok_or("local input is disabled")?;
        }
        let force_full = validate_scoped_request(&request, epoch, expected_session)?;
        let baseline = if force_full {
            SnapshotBaseline::Full
        } else {
            request.baseline
        };
        let (update, tick, (sequence, applied_tick)) =
            select_authoritative_update(state, baseline)?;
        if prediction {
            let reply = ScopedPredictionReply {
                session_id: request.session_id,
                epoch,
                applied_sequence: sequence,
                applied_tick,
                state_tick: tick,
                update,
            };
            if let Some(auth) = auth {
                let nonce = auth.next_nonce()?;
                let reply = sign_scoped_prediction_reply(&auth.key, &request, nonce, reply)?;
                reply.write_frame(&mut connection, MAX_SNAPSHOT_BYTES)?;
            } else {
                reply.write_frame(&mut connection, MAX_SNAPSHOT_BYTES)?;
            }
        } else if let Some(auth) = auth {
            let nonce = auth.next_nonce()?;
            sign_scoped_snapshot_reply(&auth.key, &request, epoch, nonce, update)?
                .write_frame(&mut connection, MAX_SNAPSHOT_BYTES)?;
        } else {
            ScopedSnapshotReply {
                session_id: request.session_id,
                epoch,
                update,
            }
            .write_frame(&mut connection, MAX_SNAPSHOT_BYTES)?;
        }
        return Ok(());
    }
    let prediction = header == PredictionUpdate::HEADER;
    let baseline = if prediction {
        local_input.ok_or("local input is disabled")?;
        SnapshotBaseline::read_request(&mut connection)?
    } else {
        SnapshotBaseline::read_request(&mut header.as_slice().chain(&mut connection))?
    };
    let confirmed = match baseline {
        SnapshotBaseline::Full => None,
        SnapshotBaseline::Confirmed { tick, state_crc32c } => Some((tick, state_crc32c)),
    };
    let (update, tick, (sequence, applied_tick)) = {
        let state = state.read().map_err(|_| "snapshot state lock poisoned")?;
        let update = match state
            .snapshots
            .update_for_confirmed(confirmed)
            .ok_or("snapshot history is empty")?
        {
            SnapshotUpdate::Full(snapshot) => {
                SnapshotUpdate::Full(Cow::Owned(snapshot.into_owned()))
            }
            SnapshotUpdate::Delta(delta) => SnapshotUpdate::Delta(delta),
            SnapshotUpdate::UpToDate => SnapshotUpdate::UpToDate,
        };
        (update, state.tick, state.applied)
    };
    if prediction {
        let prediction = PredictionUpdate {
            applied_sequence: sequence,
            applied_tick,
            state_tick: tick,
            update,
        };
        if let Some(auth) = auth {
            prediction.write_authenticated_frame(
                &mut connection,
                auth.next_nonce()?,
                &auth.key,
                MAX_SNAPSHOT_BYTES,
            )?;
        } else {
            prediction.write_frame(&mut connection, MAX_SNAPSHOT_BYTES)?;
        }
    } else if let Some(auth) = auth {
        auth.sign(update)?
            .write_frame(&mut connection, MAX_SNAPSHOT_BYTES)?;
    } else {
        update.write_frame(&mut connection, MAX_SNAPSHOT_BYTES)?;
    }
    Ok(())
}

fn serve(listener: TcpListener, endpoint: Arc<Endpoint>) -> io::Result<()> {
    let mut workers: Vec<thread::JoinHandle<()>> = Vec::with_capacity(MAX_CONCURRENT_REQUESTS);
    for connection in listener.incoming() {
        let connection = match connection {
            Ok(connection) => connection,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        workers.retain(|worker| !worker.is_finished());
        if workers.len() == MAX_CONCURRENT_REQUESTS {
            continue;
        }
        let endpoint = Arc::clone(&endpoint);
        match thread::Builder::new()
            .name("voxy-snapshot-request".into())
            .spawn(move || {
                if let Err(error) = endpoint.reply(connection) {
                    eprintln!("VOXY SERVER request failed: {error}");
                }
            }) {
            Ok(worker) => workers.push(worker),
            Err(error) => eprintln!("VOXY SERVER cannot start request worker: {error}"),
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    // Windows reserves only 1 MiB of stack for the main thread by default,
    // which debug package/scene loading can overflow before READY. Run the
    // entry point logic on a worker thread with an explicit stack budget.
    let worker = std::thread::Builder::new()
        .name("voxy-server-main".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(|| run_main().map_err(|error| error.to_string()))?;
    worker
        .join()
        .map_err(|_| "voxy_server main worker thread panicked")?
        .map_err(Into::into)
}

#[expect(
    clippy::too_many_lines,
    reason = "CLI entry parses scoped/legacy/auth/session/epoch flags and starts the endpoint"
)]
fn run_main() -> Result<()> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    #[cfg(feature = "remote-sessions")]
    if arguments.first().is_some_and(|a| a == "--connect") {
        return remote::run(&arguments[1..]);
    }
    let [package, address, rest @ ..] = arguments.as_slice() else {
        return Err(USAGE.into());
    };
    let mut local_input = false;
    let mut auth_key_path: Option<&std::ffi::OsString> = None;
    let mut epoch_arg: Option<&std::ffi::OsString> = None;
    let mut session_arg: Option<&std::ffi::OsString> = None;
    let mut allow_legacy_v1 = false;
    let mut no_session_binding = false;
    #[cfg(feature = "remote-sessions")]
    let mut tls_directory: Option<&std::ffi::OsString> = None;
    #[cfg(feature = "remote-sessions")]
    let mut identities_arg: Option<&std::ffi::OsString> = None;
    let mut index = 0;
    while index < rest.len() {
        match rest[index].to_str() {
            Some("--local-input") if !local_input => {
                local_input = true;
                index += 1;
            }
            Some("--auth-key") if auth_key_path.is_none() => {
                auth_key_path = Some(rest.get(index + 1).ok_or(USAGE)?);
                index += 2;
            }
            Some("--epoch") if epoch_arg.is_none() => {
                epoch_arg = Some(rest.get(index + 1).ok_or(USAGE)?);
                index += 2;
            }
            Some("--session") if session_arg.is_none() => {
                session_arg = Some(rest.get(index + 1).ok_or(USAGE)?);
                index += 2;
            }
            Some("--allow-legacy-v1") if !allow_legacy_v1 => {
                allow_legacy_v1 = true;
                index += 1;
            }
            Some("--no-session-binding") if !no_session_binding => {
                no_session_binding = true;
                index += 1;
            }
            #[cfg(feature = "remote-sessions")]
            Some("--tls") if tls_directory.is_none() => {
                tls_directory = Some(rest.get(index + 1).ok_or(USAGE)?);
                index += 2;
            }
            #[cfg(feature = "remote-sessions")]
            Some("--identities") if identities_arg.is_none() => {
                identities_arg = Some(rest.get(index + 1).ok_or(USAGE)?);
                index += 2;
            }
            _ => return Err(USAGE.into()),
        }
    }
    let explicit_epoch = resolve_optional_id(epoch_arg, SERVER_EPOCH_ENV, "server epoch")?;
    let expected_session = resolve_optional_id(session_arg, SERVER_SESSION_ENV, "server session")?;
    #[cfg(feature = "remote-sessions")]
    {
        allow_legacy_v1 |= env_flag(SERVER_LEGACY_V1_ENV);
        no_session_binding |= env_flag(SERVER_NO_SESSION_BINDING_ENV);
    }
    #[cfg(feature = "remote-sessions")]
    let identities_path = match identities_arg {
        Some(value) => Some(PathBuf::from(value)),
        None => std::env::var_os(SERVER_IDENTITIES_ENV).map(PathBuf::from),
    };
    let local_input_flag = local_input;
    #[cfg(feature = "remote-sessions")]
    if identities_path.is_some() {
        local_input = true;
    }
    #[cfg(feature = "remote-sessions")]
    let (transport, local_input, auth_key, auth_nonce_path) = if let Some(directory) = tls_directory
    {
        if local_input_flag || auth_key_path.is_some() {
            return Err("--tls cannot be combined with --local-input or --auth-key".into());
        }
        let server = tls::Server::load(Path::new(directory))?;
        let input = server.has_controller() || identities_path.is_some();
        let auth = server.auth_key();
        let nonce_path = auth
            .as_ref()
            .map(|_| Path::new(directory).join(TLS_AUTH_NONCE_FILE));
        (Transport::Secure(server), input, auth, nonce_path)
    } else {
        let auth = auth_key_path
            .map(|path| load_auth_key(Path::new(path)))
            .transpose()?;
        let nonce_path = auth_key_path.map(|path| auth_nonce_path(Path::new(path)));
        (Transport::Loopback, local_input, auth, nonce_path)
    };
    #[cfg(not(feature = "remote-sessions"))]
    let (transport, local_input, auth_key, auth_nonce_path) = {
        let auth = auth_key_path
            .map(|path| load_auth_key(Path::new(path)))
            .transpose()?;
        let nonce_path = auth_key_path.map(|path| auth_nonce_path(Path::new(path)));
        (Transport::Loopback, local_input, auth, nonce_path)
    };
    let address: std::net::SocketAddr =
        address.to_str().ok_or("invalid listen address")?.parse()?;
    let local = matches!(transport, Transport::Loopback);
    if local && !address.ip().is_loopback() {
        return Err("non-loopback sessions require --tls SERVER_DIRECTORY".into());
    }
    let listener = TcpListener::bind(address)?;
    let auth = match (auth_key, auth_nonce_path) {
        (Some(key), Some(path)) => Some(Auth::load(key, &path)?),
        (None, _) => None,
        (Some(_), None) => return Err("keyed session is missing its nonce high-water path".into()),
    };
    #[cfg(feature = "remote-sessions")]
    let unkeyed_epoch_path = if auth.is_none() {
        tls_directory.map(|directory| Path::new(directory).join("auth.epoch"))
    } else {
        None
    };
    #[cfg(not(feature = "remote-sessions"))]
    let unkeyed_epoch_path: Option<PathBuf> = None;
    let epoch = match explicit_epoch {
        Some(epoch) => persist_unkeyed_epoch(unkeyed_epoch_path.as_deref(), Some(epoch))?,
        None => match &auth {
            Some(auth) => auth.epoch_seed()?,
            None => persist_unkeyed_epoch(unkeyed_epoch_path.as_deref(), None)?,
        },
    };
    #[cfg(feature = "remote-sessions")]
    let identities = identities_path
        .as_deref()
        .map(|path| IdentityAuthority::new(path, epoch).map(Arc::new))
        .transpose()?;
    run_package(
        Path::new(package),
        listener,
        transport,
        local_input,
        auth,
        epoch,
        expected_session,
        allow_legacy_v1,
        no_session_binding,
        #[cfg(feature = "remote-sessions")]
        identities,
    )
}

#[cfg(feature = "remote-sessions")]
fn env_flag(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|value| value == "1")
}

fn persist_unkeyed_epoch(path: Option<&Path>, explicit: Option<u64>) -> Result<u64> {
    let Some(path) = path else {
        return Ok(explicit.unwrap_or_else(initial_nonce));
    };
    let current = PersistentClientEpoch::load(path, None)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let target = match explicit {
        Some(epoch) => {
            if epoch < current.epoch() {
                return Err(format!(
                    "server epoch {epoch} is below persisted unkeyed epoch {}",
                    current.epoch()
                )
                .into());
            }
            epoch
        }
        None => initial_nonce().max(current.epoch().saturating_add(1)),
    };
    if target > current.epoch() {
        let mut state = current;
        state
            .accept(target)
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(target)
}

fn parse_scoped_id(label: &str, value: &str) -> Result<u64> {
    let parsed = match value.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => value.parse::<u64>(),
    }
    .map_err(|_| format!("invalid {label}: {value}"))?;
    if parsed == 0 {
        return Err(format!("{label} must be non-zero").into());
    }
    Ok(parsed)
}

fn resolve_optional_id(
    flag: Option<&std::ffi::OsString>,
    env_name: &str,
    label: &str,
) -> Result<Option<u64>> {
    if let Some(flag) = flag {
        let value = flag.to_str().ok_or_else(|| format!("invalid {label}"))?;
        return parse_scoped_id(label, value).map(Some);
    }
    let Some(value) = std::env::var_os(env_name) else {
        return Ok(None);
    };
    let value = value
        .to_str()
        .ok_or_else(|| format!("invalid {label} in {env_name}"))?;
    parse_scoped_id(label, value).map(Some)
}

fn auth_nonce_path(key_path: &Path) -> PathBuf {
    let mut name = key_path.as_os_str().to_os_string();
    name.push(".nonce");
    PathBuf::from(name)
}

fn load_auth_key(path: &Path) -> Result<ReplicationKey> {
    ReplicationKey::read_file(path).map_err(|error| format!("{}: {error}", path.display()).into())
}

#[expect(
    clippy::too_many_arguments,
    reason = "endpoint setup carries transport/auth/session/legacy hardening configuration"
)]
fn run_package(
    package: &Path,
    listener: TcpListener,
    transport: Transport,
    local_input: bool,
    auth: Option<Auth>,
    epoch: u64,
    expected_session: Option<u64>,
    allow_legacy_v1: bool,
    no_session_binding: bool,
    #[cfg(feature = "remote-sessions")] identities: Option<Arc<IdentityAuthority>>,
) -> Result<()> {
    let local_address = listener.local_addr()?;
    let mut game = match transport {
        Transport::Loopback => {
            #[cfg(feature = "remote-sessions")]
            if identities.is_some() {
                HeadlessGame::portable_package(package, None)?
            } else {
                let host = GameHost::new(editor_component_registry()?);
                HeadlessGame::open_package(package, host)?
            }
            #[cfg(not(feature = "remote-sessions"))]
            {
                let host = GameHost::new(editor_component_registry()?);
                HeadlessGame::open_package(package, host)?
            }
        }
        #[cfg(feature = "remote-sessions")]
        Transport::Secure(_) => HeadlessGame::portable_package(package, None)?,
    };
    let mut history = SnapshotRollbackBuffer::new(HISTORY_TICKS);
    let (initial, character) = capture(&game, local_input)?;
    let mut published_tick = initial.tick;
    history.push(initial)?;
    let state = Arc::new(RwLock::new(PublishedState {
        snapshots: history,
        tick: published_tick,
        applied: (0, 0),
        character,
    }));
    let (input, commands) = mpsc::sync_channel(INPUT_QUEUE_CAPACITY);
    let (checkpoints, requests) = mpsc::sync_channel(MAX_CONCURRENT_REQUESTS);
    #[cfg(not(feature = "remote-sessions"))]
    drop(checkpoints);
    let endpoint = Arc::new(Endpoint {
        input: local_input.then(|| LocalInput {
            commands: input,
            last: Mutex::new(None),
        }),
        transport,
        auth,
        state: Arc::clone(&state),
        epoch,
        expected_session,
        allow_legacy_v1,
        no_session_binding,
        #[cfg(feature = "remote-sessions")]
        checkpoints,
        #[cfg(feature = "remote-sessions")]
        identities,
    });
    let network = thread::Builder::new()
        .name("voxy-snapshot-server".into())
        .spawn(move || serve(listener, endpoint))?;
    println!("VOXY SERVER READY {local_address}");

    let step = Duration::from_secs_f64(STEP_SECONDS);
    let mut deadline = Instant::now() + step;
    let mut active_input = None;
    while !network.is_finished() {
        thread::sleep(deadline.saturating_duration_since(Instant::now()));
        if active_input.is_none() {
            active_input = commands.try_recv().ok();
            if let Some(command) = &active_input {
                game.key(command.key, true)?;
            }
        }
        game.advance(STEP_SECONDS)?;
        if game.fixed_ticks() > published_tick {
            let completed_input = active_input.take();
            if let Some(command) = &completed_input {
                game.key(command.key, false)?;
            }
            let (snapshot, character) = capture(&game, local_input)?;
            published_tick = snapshot.tick;
            let mut state = state.write().map_err(|_| "snapshot state lock poisoned")?;
            state.snapshots.push(snapshot)?;
            state.tick = published_tick;
            state.character = character;
            if let Some(sequence) = completed_input.and_then(|command| command.sequence) {
                state.applied = (sequence, published_tick);
            }
        }
        let applied = state
            .read()
            .map_err(|_| "snapshot state lock poisoned")?
            .applied;
        if active_input.is_none() {
            checkpoint::answer_pending(&requests, &game, applied);
        }
        deadline = (deadline + step).max(Instant::now());
    }
    game.stop()?;
    network
        .join()
        .map_err(|_| "snapshot server thread panicked")??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn key() -> ReplicationKey {
        ReplicationKey::from_bytes([0x51; 32])
    }

    #[test]
    fn nonce_seed_is_wall_clock_and_reply_nonces_are_atomic_and_monotonic() {
        let before = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let auth = Auth::new(key());
        let after_start = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let first = auth.next_nonce().unwrap();
        let second = auth.next_nonce().unwrap();
        assert!(initial_nonce() >= 1);
        assert!(u128::from(first) + 1_000_000_000 >= before);
        assert!(u128::from(first) <= after_start + 1_000_000_000);
        assert_eq!(second, first + 1);

        let base = auth.next_nonce().unwrap();
        let mut values: Vec<u64> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    let auth = &auth;
                    scope.spawn(move || {
                        (0..100)
                            .map(|_| auth.next_nonce().unwrap())
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().unwrap())
                .collect()
        });
        values.sort_unstable();
        assert_eq!(values.len(), 400);
        assert!(values.windows(2).all(|pair| pair[1] == pair[0] + 1));
        assert!(values[0] > base);

        // A later process seed advances past an earlier one on the wall clock.
        let earlier = Auth::new(key()).next_nonce().unwrap();
        std::thread::sleep(Duration::from_millis(2));
        let later = Auth::new(key()).next_nonce().unwrap();
        assert!(later > earlier);
    }

    fn temp_nonce_dir(name: &str) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voxy-server-nonce-{}-{unique}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn key_nonce_path_appends_suffix() {
        assert_eq!(
            auth_nonce_path(Path::new("sessions/auth.key")),
            PathBuf::from("sessions/auth.key.nonce")
        );
    }

    #[test]
    fn persistent_nonce_high_water_survives_restart_and_clock_rollback() {
        let dir = temp_nonce_dir("persistent");
        let path = dir.join("auth.nonce");
        let key = key();
        let future = initial_nonce() + 10 * SERVER_NONCE_BLOCK;
        let seeded =
            ServerNonceCounter::load_or_reserve(&path, &key, future, SERVER_NONCE_BLOCK).unwrap();
        let seeded_end = seeded.reserved_block().end;
        assert_eq!(seeded.reserved_block().base, future);
        drop(seeded);

        // Auth::load observes a wall clock well below the injected high-water.
        let auth = Auth::load(key.clone(), &path).unwrap();
        let first = auth.next_nonce().unwrap();
        assert!(
            first >= seeded_end,
            "first nonce {first} did not exceed stored high-water {seeded_end}"
        );
        assert!(first > future);
        assert_eq!(auth.next_nonce().unwrap(), first + 1);
        let block = ServerNonceCounter::read_reserved_block(&path, &key)
            .unwrap()
            .unwrap();
        assert!(block.base >= seeded_end);
        assert!(first >= block.base && first < block.end);
        drop(auth);

        // Repeated restarts advance the persisted high-water even with a low
        // wall-clock seed.
        let restarted = Auth::load_with(key.clone(), &path, 1, SERVER_NONCE_BLOCK).unwrap();
        let second = restarted.next_nonce().unwrap();
        assert!(second >= block.end);
        assert!(second > first);
        let next_block = ServerNonceCounter::read_reserved_block(&path, &key)
            .unwrap()
            .unwrap();
        assert!(next_block.base >= block.end);
        assert!(next_block.end > next_block.base);

        // Missing files start unwatermarked; corrupt and wrong-key files fail
        // closed.
        let missing = dir.join("missing.nonce");
        assert_eq!(
            ServerNonceCounter::read_reserved_block(&missing, &key).unwrap(),
            None
        );
        let corrupt = dir.join("corrupt.nonce");
        std::fs::write(&corrupt, b"corrupt").unwrap();
        assert!(Auth::load(key.clone(), &corrupt).is_err());
        let other = ReplicationKey::from_bytes([0x52; 32]);
        assert!(Auth::load(other, &path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn persistent_nonce_block_exhaustion_reserves_next_block() {
        let dir = temp_nonce_dir("exhaustion");
        let path = dir.join("auth.nonce");
        let key = key();
        let auth = Auth::load_with(key.clone(), &path, 100, 2).unwrap();
        assert_eq!(auth.next_nonce().unwrap(), 100);
        assert_eq!(auth.next_nonce().unwrap(), 101);
        assert_eq!(auth.next_nonce().unwrap(), 102);
        let block = ServerNonceCounter::read_reserved_block(&path, &key)
            .unwrap()
            .unwrap();
        assert_eq!(block.base, 102);
        assert_eq!(block.end, 104);
        assert_eq!(auth.next_nonce().unwrap(), 103);
        drop(auth);

        let restarted = Auth::load_with(key.clone(), &path, 0, 2).unwrap();
        assert_eq!(restarted.next_nonce().unwrap(), 104);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
