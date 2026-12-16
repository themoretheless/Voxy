//! A small client for the same session protocol consumed by automation and QA.
//!
//! `watch` uses the scoped v2 snapshot protocol: by default the client session
//! is derived from the authenticated TLS client certificate identity (so TLS
//! servers bind sessions by default), with `VOXY_CLIENT_SESSION` as an explicit
//! non-zero override (matching a server `--session`/opt-out). The accepted
//! epoch is read from anchored `CLIENT_DIRECTORY/auth.epoch` (keyed-BLAKE3
//! tagged when `auth.key` is present), and replies are scoped unkeyed/keyed
//! records. Reply parsing stages a clone of the receiver; epoch and replay
//! watermark are persisted before the staged state is committed or printed, so
//! a failed/locked/corrupt persistence write leaves state and output
//! untouched. Old-epoch/higher-tick replies are rejected before printing or
//! advancing any watermark; transport failures reconnect bounded to
//! [`WATCH_ATTEMPTS`]. `send`, `applied` and `save` use scoped
//! input/ack/applied/checkpoint request and record families by default with
//! the same persisted epoch/session handling; `VOXY_CLIENT_LEGACY=1` keeps
//! legacy v1 requests for older servers (which must opt in with
//! `--allow-legacy-v1`) and does not read or validate `auth.epoch` (scoped
//! paths load it only after selecting the scoped flow and fail closed on
//! corrupt, unanchored or foreign-key epoch files).
//!
//! Identity mode is opt-in on the client with `--identity NAME` /
//! `--identity-key FILE` or `VOXY_CLIENT_IDENTITY`/`VOXY_CLIENT_IDENTITY_KEY`
//! (default key `CLIENT_DIRECTORY/<name>.key`). It uses versioned `VXID\x01`
//! requests and `VXIR\x01` keyed replies binding identity/role/generation/nonce
//! and stores per-identity `identity.<name>.watermark`/`epoch` anchored state.
//! Implicit identity sessions are fresh random tokens per invocation/attempt;
//! `VOXY_CLIENT_SESSION` pins an explicit token (useful for revocation/session
//! invalidation tests). Identity replies are verified and replay-checked before
//! parsing inner scoped payloads and before epoch/watermark persistence.
use super::{
    APPLIED_INPUT_HEADER, MAX_SNAPSHOT_BYTES, Result, SEQUENCED_INPUT_HEADER, checkpoint,
    parse_scoped_id, tls,
};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;
use voxy_scene::{
    AuthenticatedRecordKind, AuthenticatedReply, IdentityCommand, IdentityReply, IdentityWireError,
    NonceWatermark, PersistentWatermark, ReplicationClient, ReplicationKey,
    SCOPED_APPLIED_INPUT_REPLY_HEADER, SCOPED_APPLIED_INPUT_REQUEST_HEADER,
    SCOPED_CHECKPOINT_REPLY_HEADER, SCOPED_CHECKPOINT_REQUEST_HEADER,
    SCOPED_SEQUENCED_INPUT_ACK_HEADER, SCOPED_SEQUENCED_INPUT_REQUEST_HEADER,
    SceneDeltaStreamError, ScopedAuthenticatedSnapshotReply, ScopedCommandRequest,
    ScopedSnapshotReply, SnapshotUpdate, authenticated_prefix_u64, encode_baseline_body,
    encode_identity_request, random_identity_session_id, read_authenticated_record,
    read_scoped_record, scoped_record_scope, validate_identity_name,
};

const USAGE: &str = "usage: voxy_server --connect IP:PORT SERVER_NAME CLIENT_DIRECTORY [--identity NAME] [--identity-key FILE] {watch COUNT INTERVAL_MS | send SEQUENCE left|right|jump | applied | save NEW.slot}; keyed commands verify replies with CLIENT_DIRECTORY/auth.key and persist replay state in CLIENT_DIRECTORY/auth.watermark; scoped watch/send/applied/save persist the accepted epoch in CLIENT_DIRECTORY/auth.epoch (anchored + locked) and use VOXY_CLIENT_SESSION (optional non-zero override) or the TLS client certificate identity session; --identity/VOXY_CLIENT_IDENTITY (optionally with --identity-key/VOXY_CLIENT_IDENTITY_KEY or CLIENT_DIRECTORY/<name>.key) uses identity-mode VXID/VXIR wire and identity.<name>.watermark/epoch state; set VOXY_CLIENT_LEGACY=1 to use legacy v1 requests against older servers that enable --allow-legacy-v1 (ignores auth.epoch)";
const WATERMARK_FILE: &str = "auth.watermark";
const EPOCH_FILE: &str = "auth.epoch";
// `auth.epoch`: magic + epoch u64 BE; with `auth.key`, a keyed-BLAKE3 tag
// (`EPOCH_TAG_DOMAIN`, nonce 0, empty prefix, epoch bytes) follows.
#[cfg(test)]
const EPOCH_MAGIC: &[u8] = b"VOXYEPOCH\x01";
#[cfg(test)]
const EPOCH_TAG_DOMAIN: &[u8] = b"voxy.replication.client-epoch.v1";
const CLIENT_SESSION_ENV: &str = "VOXY_CLIENT_SESSION";
const CLIENT_LEGACY_ENV: &str = "VOXY_CLIENT_LEGACY";
const CLIENT_IDENTITY_ENV: &str = "VOXY_CLIENT_IDENTITY";
const CLIENT_IDENTITY_KEY_ENV: &str = "VOXY_CLIENT_IDENTITY_KEY";
const WATCH_ATTEMPTS: usize = 3;
const WATCH_RETRY_DELAY: Duration = Duration::from_millis(25);

#[derive(Debug)]
struct WatchReply {
    kind: &'static str,
    tick: u64,
    crc32c: u32,
    objects: usize,
}

fn update_kind(update: &SnapshotUpdate<'_>) -> &'static str {
    match update {
        SnapshotUpdate::UpToDate => "unchanged",
        SnapshotUpdate::Full(_) => "full",
        SnapshotUpdate::Delta(_) => "delta",
    }
}

fn client_session_override() -> Result<Option<u64>> {
    let Some(value) = std::env::var_os(CLIENT_SESSION_ENV) else {
        return Ok(None);
    };
    let value = value
        .to_str()
        .ok_or("invalid client session in VOXY_CLIENT_SESSION")?;
    parse_scoped_id("client session", value).map(Some)
}

fn new_scoped_client(client: &tls::Client) -> Result<ReplicationClient> {
    let session_id = match client_session_override()? {
        Some(session_id) => session_id,
        None => client.identity_session_id(),
    };
    Ok(ReplicationClient::with_session(session_id)?)
}

fn legacy_mode() -> bool {
    std::env::var_os(CLIENT_LEGACY_ENV).is_some_and(|value| value == "1")
}

fn new_scoped_session_id(client: &tls::Client) -> Result<u64> {
    Ok(new_scoped_client(client)?.session_id())
}

fn write_scoped_request(
    stream: &mut impl Write,
    header: [u8; 5],
    session_id: u64,
    epoch: u64,
    body: &[u8],
) -> Result<()> {
    let scope = ScopedCommandRequest::new(session_id, epoch)?;
    stream.write_all(&header)?;
    scope.write(stream)?;
    stream.write_all(body)?;
    Ok(())
}

/// Durable last accepted server epoch for one client directory. Loaded only
/// for scoped watch/send/applied/save paths; legacy fallback ignores it.
///
/// Backed by [`voxy_scene::PersistentClientEpoch`]: the primary file keeps the
/// keyed/unkeyed `VOXYEPOCH\x01` layout, a sibling `.anchor` companion detects
/// primary-only rollback, companion/primary deletion, tamper and torn writes
/// (loads bounded-retry transient torn-pair gaps), and a sibling lock makes
/// multi-process epoch updates converge on the maximum. Restoring both files to
/// an older consistent pair (full-pair rollback) remains an inherent limit and
/// can replay an older epoch.
pub(super) struct ClientEpoch {
    inner: voxy_scene::PersistentClientEpoch,
}

impl ClientEpoch {
    pub(super) fn load(directory: &Path, key: Option<&ReplicationKey>) -> Result<Self> {
        Self::load_path(&directory.join(EPOCH_FILE), key)
    }

    pub(super) fn load_path(path: &Path, key: Option<&ReplicationKey>) -> Result<Self> {
        let inner = voxy_scene::PersistentClientEpoch::load(path, key)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Self { inner })
    }

    pub(super) fn epoch(&self) -> u64 {
        self.inner.epoch()
    }

    pub(super) fn accept(&mut self, epoch: u64) -> Result<()> {
        self.inner
            .accept(epoch)
            .map_err(|error| error.to_string().into())
    }
}

fn read_scoped_watch_reply(
    stream: &mut impl Read,
    receiver: &mut ReplicationClient,
    auth: Option<&ReplicationKey>,
) -> Result<(WatchReply, Option<u64>)> {
    let (kind, nonce) = match auth {
        Some(key) => {
            let reply = ScopedAuthenticatedSnapshotReply::read_frame(stream, MAX_SNAPSHOT_BYTES)?;
            let kind = update_kind(&reply.update);
            let nonce = reply.nonce;
            receiver.accept_authenticated_scoped(reply, key)?;
            (kind, Some(nonce))
        }
        None => {
            let reply = ScopedSnapshotReply::read_frame(stream, MAX_SNAPSHOT_BYTES)?;
            let kind = update_kind(&reply.update);
            receiver.accept_scoped(reply)?;
            (kind, None)
        }
    };
    let state = receiver.confirmed().ok_or("no authoritative state")?;
    Ok((
        WatchReply {
            kind,
            tick: state.tick,
            crc32c: state.state_crc32c,
            objects: state.document.objects.len(),
        },
        nonce,
    ))
}

enum WatchAttemptError {
    Retryable(Box<dyn std::error::Error>),
    Fatal(Box<dyn std::error::Error>),
}

fn scoped_watch_attempt(
    client: &tls::Client,
    receiver: &ReplicationClient,
    auth: Option<&ReplicationKey>,
    epoch_hint: u64,
) -> std::result::Result<(WatchReply, Option<u64>, ReplicationClient), WatchAttemptError> {
    let mut stream = client.connect().map_err(WatchAttemptError::Retryable)?;
    let mut request = receiver.request_scoped();
    request.epoch = epoch_hint;
    request
        .write_snapshot_request(&mut stream)
        .map_err(|error| WatchAttemptError::Retryable(error.into()))?;
    stream
        .flush()
        .map_err(|error| WatchAttemptError::Retryable(error.into()))?;
    // Stage the reply on a clone: epoch and replay-watermark persistence happen
    // in the caller before the staged receiver is committed or printed.
    let mut staged = receiver.clone();
    let (reply, nonce) =
        read_scoped_watch_reply(&mut stream, &mut staged, auth).map_err(|error| {
            let retryable = error
                .downcast_ref::<SceneDeltaStreamError>()
                .is_some_and(|error| matches!(error, SceneDeltaStreamError::Io(_)));
            if retryable {
                WatchAttemptError::Retryable(error)
            } else {
                WatchAttemptError::Fatal(error)
            }
        })?;
    Ok((reply, nonce, staged))
}

fn read_watch_reply(
    stream: &mut impl Read,
    receiver: &mut ReplicationClient,
    auth: Option<&ReplicationKey>,
    watermark: Option<&mut PersistentWatermark>,
) -> Result<WatchReply> {
    let kind = match auth {
        Some(key) => {
            let watermark = watermark.ok_or("keyed snapshot reply requires a replay watermark")?;
            let reply = AuthenticatedReply::read_frame(stream, MAX_SNAPSHOT_BYTES)?;
            let kind = update_kind(&reply.update);
            let nonce = reply.nonce;
            // Apply to a staged receiver and persist the replay watermark first;
            // a watermark write/lock failure must not expose or commit the reply.
            let mut staged = receiver.clone();
            staged.accept_authenticated(reply, key)?;
            watermark.accept(nonce)?;
            *receiver = staged;
            kind
        }
        None => {
            let reply = SnapshotUpdate::read_frame(stream, MAX_SNAPSHOT_BYTES)?;
            let kind = update_kind(&reply);
            receiver.accept(reply)?;
            kind
        }
    };
    let state = receiver.confirmed().ok_or("no authoritative state")?;
    Ok(WatchReply {
        kind,
        tick: state.tick,
        crc32c: state.state_crc32c,
        objects: state.document.objects.len(),
    })
}

fn text(value: &OsString) -> Result<&str> {
    value.to_str().ok_or_else(|| USAGE.into())
}

fn watch(
    client: &tls::Client,
    auth: Option<&ReplicationKey>,
    mut watermark: Option<&mut PersistentWatermark>,
    epoch_state: &mut ClientEpoch,
    count: usize,
    interval_ms: u64,
) -> Result<()> {
    if !(1..=36000).contains(&count) || interval_ms > 60_000 {
        return Err("invalid watch count or interval".into());
    }
    let mut receiver = new_scoped_client(client)?;
    for i in 0..count {
        if i != 0 {
            std::thread::sleep(Duration::from_millis(interval_ms));
        }
        let mut attempts = 0;
        let (reply, nonce, staged) = loop {
            attempts += 1;
            match scoped_watch_attempt(client, &receiver, auth, epoch_state.epoch()) {
                Ok(value) => break value,
                Err(WatchAttemptError::Fatal(error)) => return Err(error),
                Err(WatchAttemptError::Retryable(error)) if attempts >= WATCH_ATTEMPTS => {
                    return Err(
                        format!("scoped watch failed after {attempts} attempts: {error}").into(),
                    );
                }
                Err(WatchAttemptError::Retryable(_)) => {
                    std::thread::sleep(WATCH_RETRY_DELAY);
                    // Reconnect with the identity-derived (or explicit)
                    // session and re-request a full baseline; persisted epoch
                    // remains the ordering authority.
                    receiver = new_scoped_client(client)?;
                }
            }
        };
        let server_epoch = staged.epoch();
        if server_epoch < epoch_state.epoch() {
            return Err(format!(
                "stale server epoch {server_epoch}; persisted client epoch is {}",
                epoch_state.epoch()
            )
            .into());
        }
        epoch_state.accept(server_epoch)?;
        if let (Some(nonce), Some(watermark)) = (nonce, watermark.as_deref_mut()) {
            watermark.accept(nonce)?;
        }
        receiver = staged;
        println!(
            "{}",
            serde_json::json!({"tick":reply.tick,"crc32c":reply.crc32c,
            "objects":reply.objects,"kind":reply.kind})
        );
    }
    Ok(())
}

fn watch_legacy(
    client: &tls::Client,
    auth: Option<&ReplicationKey>,
    mut watermark: Option<&mut PersistentWatermark>,
    count: usize,
    interval_ms: u64,
) -> Result<()> {
    let mut receiver = ReplicationClient::new();
    for i in 0..count {
        if i != 0 {
            std::thread::sleep(Duration::from_millis(interval_ms));
        }
        let mut stream = client.connect()?;
        receiver.request().write_request(&mut stream)?;
        stream.flush()?;
        let reply = read_watch_reply(&mut stream, &mut receiver, auth, watermark.as_deref_mut())?;
        println!(
            "{}",
            serde_json::json!({"tick":reply.tick,"crc32c":reply.crc32c,
            "objects":reply.objects,"kind":reply.kind})
        );
    }
    Ok(())
}

fn read_input_ack(
    stream: &mut impl Read,
    auth: Option<&ReplicationKey>,
    watermark: &mut NonceWatermark,
) -> Result<u64> {
    match auth {
        Some(key) => {
            let record = read_authenticated_record(
                stream,
                AuthenticatedRecordKind::InputAck,
                MAX_SNAPSHOT_BYTES,
            )?;
            watermark.accept_record(key, AuthenticatedRecordKind::InputAck, &record)?;
            Ok(authenticated_prefix_u64(&record.prefix, 0)?)
        }
        None => {
            let mut reply = [0u8; 5];
            stream.read_exact(&mut reply)?;
            if reply != SEQUENCED_INPUT_HEADER {
                return Err("unexpected server reply".into());
            }
            let mut accepted = [0u8; 8];
            stream.read_exact(&mut accepted)?;
            Ok(u64::from_be_bytes(accepted))
        }
    }
}

fn read_applied_input(
    stream: &mut impl Read,
    auth: Option<&ReplicationKey>,
    watermark: &mut NonceWatermark,
) -> Result<(u64, u64)> {
    match auth {
        Some(key) => {
            let record = read_authenticated_record(
                stream,
                AuthenticatedRecordKind::AppliedInput,
                MAX_SNAPSHOT_BYTES,
            )?;
            watermark.accept_record(key, AuthenticatedRecordKind::AppliedInput, &record)?;
            Ok((
                authenticated_prefix_u64(&record.prefix, 0)?,
                authenticated_prefix_u64(&record.prefix, 8)?,
            ))
        }
        None => {
            let mut reply = [0u8; 5];
            stream.read_exact(&mut reply)?;
            if reply != APPLIED_INPUT_HEADER {
                return Err("unexpected server reply".into());
            }
            let mut data = [0u8; 16];
            stream.read_exact(&mut data)?;
            Ok((
                u64::from_be_bytes(data[..8].try_into()?),
                u64::from_be_bytes(data[8..].try_into()?),
            ))
        }
    }
}

fn accept_input_ack(
    stream: &mut impl Read,
    expected_sequence: u64,
    auth: Option<&ReplicationKey>,
    watermark: Option<&mut PersistentWatermark>,
) -> Result<u64> {
    if auth.is_some() && watermark.is_none() {
        return Err("keyed input acknowledgement requires a replay watermark".into());
    }
    let mut local =
        NonceWatermark::from_last(watermark.as_ref().and_then(|watermark| watermark.last()));
    let accepted = read_input_ack(stream, auth, &mut local)?;
    if accepted != expected_sequence || expected_sequence == 0 {
        return Err("input acknowledgement mismatch".into());
    }
    if let Some(watermark) = watermark {
        watermark.accept(local.last().ok_or("missing authenticated nonce")?)?;
    }
    Ok(accepted)
}

fn accept_applied_input(
    stream: &mut impl Read,
    auth: Option<&ReplicationKey>,
    watermark: Option<&mut PersistentWatermark>,
) -> Result<(u64, u64)> {
    if auth.is_some() && watermark.is_none() {
        return Err("keyed applied input requires a replay watermark".into());
    }
    let mut local =
        NonceWatermark::from_last(watermark.as_ref().and_then(|watermark| watermark.last()));
    let (sequence, applied) = read_applied_input(stream, auth, &mut local)?;
    if auth.is_some() && (sequence == 0) != (applied == 0) {
        return Err("applied input acknowledgement mismatch".into());
    }
    if let Some(watermark) = watermark {
        watermark.accept(local.last().ok_or("missing authenticated nonce")?)?;
    }
    Ok((sequence, applied))
}

fn accept_scoped_input_ack(
    reader: &mut impl Read,
    expected_sequence: u64,
    session_id: u64,
    auth: Option<&ReplicationKey>,
    watermark: Option<&mut PersistentWatermark>,
    epoch_state: &mut ClientEpoch,
) -> Result<u64> {
    if expected_sequence == 0 {
        return Err("input acknowledgement mismatch".into());
    }
    match auth {
        Some(key) => {
            let watermark =
                watermark.ok_or("keyed input acknowledgement requires a replay watermark")?;
            let (server_epoch, record) = read_scoped_record(
                reader,
                AuthenticatedRecordKind::ScopedInputAck,
                session_id,
                key,
                MAX_SNAPSHOT_BYTES,
            )?;
            let (_, _, family) = scoped_record_scope(&record.prefix)?;
            let accepted = authenticated_prefix_u64(family, 0)?;
            if accepted != expected_sequence {
                return Err("input acknowledgement mismatch".into());
            }
            let mut local = NonceWatermark::from_last(watermark.last());
            local.accept_record(key, AuthenticatedRecordKind::ScopedInputAck, &record)?;
            epoch_state.accept(server_epoch)?;
            watermark.accept(local.last().ok_or("missing authenticated nonce")?)?;
            Ok(accepted)
        }
        None => {
            let mut header = [0u8; 5];
            reader.read_exact(&mut header)?;
            if header != SCOPED_SEQUENCED_INPUT_ACK_HEADER {
                return Err("unexpected server reply".into());
            }
            let scope = ScopedCommandRequest::read(reader)?;
            if scope.session_id != session_id || session_id == 0 {
                return Err("replication session mismatch".into());
            }
            if scope.epoch == 0 {
                return Err("invalid server epoch".into());
            }
            let mut accepted = [0u8; 8];
            reader.read_exact(&mut accepted)?;
            let accepted = u64::from_be_bytes(accepted);
            if accepted != expected_sequence {
                return Err("input acknowledgement mismatch".into());
            }
            epoch_state.accept(scope.epoch)?;
            Ok(accepted)
        }
    }
}

fn accept_scoped_applied(
    reader: &mut impl Read,
    session_id: u64,
    auth: Option<&ReplicationKey>,
    watermark: Option<&mut PersistentWatermark>,
    epoch_state: &mut ClientEpoch,
) -> Result<(u64, u64)> {
    match auth {
        Some(key) => {
            let watermark = watermark.ok_or("keyed applied input requires a replay watermark")?;
            let (server_epoch, record) = read_scoped_record(
                reader,
                AuthenticatedRecordKind::ScopedAppliedInput,
                session_id,
                key,
                MAX_SNAPSHOT_BYTES,
            )?;
            let (_, _, family) = scoped_record_scope(&record.prefix)?;
            let sequence = authenticated_prefix_u64(family, 0)?;
            let applied = authenticated_prefix_u64(family, 8)?;
            if (sequence == 0) != (applied == 0) {
                return Err("applied input acknowledgement mismatch".into());
            }
            let mut local = NonceWatermark::from_last(watermark.last());
            local.accept_record(key, AuthenticatedRecordKind::ScopedAppliedInput, &record)?;
            epoch_state.accept(server_epoch)?;
            watermark.accept(local.last().ok_or("missing authenticated nonce")?)?;
            Ok((sequence, applied))
        }
        None => {
            let mut header = [0u8; 5];
            reader.read_exact(&mut header)?;
            if header != SCOPED_APPLIED_INPUT_REPLY_HEADER {
                return Err("unexpected server reply".into());
            }
            let scope = ScopedCommandRequest::read(reader)?;
            if scope.session_id != session_id || session_id == 0 {
                return Err("replication session mismatch".into());
            }
            if scope.epoch == 0 {
                return Err("invalid server epoch".into());
            }
            let mut numbers = [0u8; 16];
            reader.read_exact(&mut numbers)?;
            let sequence = u64::from_be_bytes(numbers[..8].try_into()?);
            let applied = u64::from_be_bytes(numbers[8..].try_into()?);
            if (sequence == 0) != (applied == 0) {
                return Err("applied input acknowledgement mismatch".into());
            }
            epoch_state.accept(scope.epoch)?;
            Ok((sequence, applied))
        }
    }
}

struct ClientIdentitySelection {
    name: String,
    key: ReplicationKey,
}

fn parse_identity_options(
    tail: &[OsString],
) -> Result<(Option<String>, Option<OsString>, &[OsString])> {
    let mut name: Option<String> = None;
    let mut key_path: Option<OsString> = None;
    let mut index = 0_usize;
    while index < tail.len() {
        match text(&tail[index])? {
            "--identity" if name.is_none() => {
                let value = tail.get(index + 1).ok_or(USAGE)?;
                name = Some(text(value)?.to_string());
                index += 2;
            }
            "--identity-key" if key_path.is_none() => {
                let value = tail.get(index + 1).ok_or(USAGE)?;
                key_path = Some(value.clone());
                index += 2;
            }
            _ => break,
        }
    }
    Ok((name, key_path, &tail[index..]))
}

#[expect(
    clippy::too_many_lines,
    reason = "single CLI dispatch covers scoped, legacy and identity-mode watch/send/applied/save"
)]
pub(super) fn run(args: &[OsString]) -> Result<()> {
    let [address, name, directory, tail @ ..] = args else {
        return Err(USAGE.into());
    };
    let client = tls::Client::load(Path::new(directory), text(name)?, text(address)?.parse()?)?;
    let (mut identity_name, mut identity_key_path, tail) = parse_identity_options(tail)?;
    if identity_name.is_none()
        && let Some(value) = std::env::var_os(CLIENT_IDENTITY_ENV)
    {
        identity_name = Some(text(&value)?.to_string());
    }
    if identity_key_path.is_none()
        && let Some(value) = std::env::var_os(CLIENT_IDENTITY_KEY_ENV)
    {
        identity_key_path = Some(value);
    }
    if let Some(identity) = identity_name {
        validate_identity_name(&identity, 64)
            .map_err(|reason| format!("invalid client identity '{identity}': {reason}"))?;
        let key_path = identity_key_path.map_or_else(
            || Path::new(directory).join(format!("{identity}.key")),
            std::path::PathBuf::from,
        );
        let key = ReplicationKey::read_file(&key_path)
            .map_err(|error| format!("{}: {error}", key_path.display()))?;
        return run_identity(
            &client,
            Path::new(directory),
            ClientIdentitySelection {
                name: identity,
                key,
            },
            tail,
        );
    }
    if identity_key_path.is_some() {
        return Err("--identity-key requires --identity/VOXY_CLIENT_IDENTITY".into());
    }
    let [command, rest @ ..] = tail else {
        return Err(USAGE.into());
    };
    let auth = tls::optional_auth_key(Path::new(directory))?;
    let mut watermark = match auth.as_ref() {
        Some(key) => Some(PersistentWatermark::load(
            Path::new(directory).join(WATERMARK_FILE),
            key,
        )?),
        None => None,
    };
    let legacy = legacy_mode();
    let result = match (text(command)?, rest) {
        ("watch", [count, interval]) => {
            let count = text(count)?.parse()?;
            let interval = text(interval)?.parse()?;
            if legacy {
                return watch_legacy(&client, auth.as_ref(), watermark.as_mut(), count, interval);
            }
            let mut epoch_state = ClientEpoch::load(Path::new(directory), auth.as_ref())?;
            return watch(
                &client,
                auth.as_ref(),
                watermark.as_mut(),
                &mut epoch_state,
                count,
                interval,
            );
        }
        ("save", [destination]) => {
            if legacy {
                let mut stream = client.connect()?;
                stream.write_all(&checkpoint::HEADER)?;
                stream.flush()?;
                checkpoint::receive(
                    &mut stream,
                    Path::new(destination),
                    auth.as_ref(),
                    watermark.as_mut(),
                )?
            } else {
                let mut epoch_state = ClientEpoch::load(Path::new(directory), auth.as_ref())?;
                let mut stream = client.connect()?;
                let session_id = new_scoped_session_id(&client)?;
                write_scoped_request(
                    &mut stream,
                    SCOPED_CHECKPOINT_REQUEST_HEADER,
                    session_id,
                    epoch_state.epoch(),
                    &[],
                )?;
                stream.flush()?;
                checkpoint::receive_scoped(
                    &mut stream,
                    Path::new(destination),
                    auth.as_ref(),
                    watermark.as_mut(),
                    &mut epoch_state,
                    session_id,
                )?
            }
        }
        ("send", [number, key]) => {
            let sequence: u64 = text(number)?.parse()?;
            let key_byte = match text(key)? {
                "left" => 0,
                "right" => 1,
                "jump" => 2,
                _ => return Err(USAGE.into()),
            };
            if legacy {
                let mut stream = client.connect()?;
                stream.write_all(&SEQUENCED_INPUT_HEADER)?;
                stream.write_all(&sequence.to_be_bytes())?;
                stream.write_all(&[key_byte])?;
                stream.flush()?;
                accept_input_ack(&mut stream, sequence, auth.as_ref(), watermark.as_mut())?;
            } else {
                let mut epoch_state = ClientEpoch::load(Path::new(directory), auth.as_ref())?;
                let mut stream = client.connect()?;
                let session_id = new_scoped_session_id(&client)?;
                let mut body = [0u8; 9];
                body[..8].copy_from_slice(&sequence.to_be_bytes());
                body[8] = key_byte;
                write_scoped_request(
                    &mut stream,
                    SCOPED_SEQUENCED_INPUT_REQUEST_HEADER,
                    session_id,
                    epoch_state.epoch(),
                    &body,
                )?;
                stream.flush()?;
                accept_scoped_input_ack(
                    &mut stream,
                    sequence,
                    session_id,
                    auth.as_ref(),
                    watermark.as_mut(),
                    &mut epoch_state,
                )?;
            }
            serde_json::json!({"accepted":sequence})
        }
        ("applied", []) => {
            if legacy {
                let mut stream = client.connect()?;
                stream.write_all(&APPLIED_INPUT_HEADER)?;
                stream.flush()?;
                let (sequence, applied) =
                    accept_applied_input(&mut stream, auth.as_ref(), watermark.as_mut())?;
                serde_json::json!({"sequence":sequence,"applied":applied})
            } else {
                let mut epoch_state = ClientEpoch::load(Path::new(directory), auth.as_ref())?;
                let mut stream = client.connect()?;
                let session_id = new_scoped_session_id(&client)?;
                write_scoped_request(
                    &mut stream,
                    SCOPED_APPLIED_INPUT_REQUEST_HEADER,
                    session_id,
                    epoch_state.epoch(),
                    &[],
                )?;
                stream.flush()?;
                let (sequence, applied) = accept_scoped_applied(
                    &mut stream,
                    session_id,
                    auth.as_ref(),
                    watermark.as_mut(),
                    &mut epoch_state,
                )?;
                serde_json::json!({"sequence":sequence,"applied":applied})
            }
        }
        _ => return Err(USAGE.into()),
    };
    println!("{result}");
    Ok(())
}

fn identity_session_id(explicit: Option<u64>) -> u64 {
    explicit.unwrap_or_else(random_identity_session_id)
}

struct IdentityReplyData {
    reply: IdentityReply,
    inner: Vec<u8>,
}

fn identity_round_trip(
    client: &tls::Client,
    selection: &ClientIdentitySelection,
    watermark: &PersistentWatermark,
    epoch_state: &ClientEpoch,
    session_id: u64,
    command: IdentityCommand,
    body: &[u8],
) -> Result<IdentityReplyData> {
    let request = encode_identity_request(
        &selection.key,
        command,
        &selection.name,
        session_id,
        epoch_state.epoch(),
        body,
    )
    .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
    let mut stream = client.connect()?;
    stream.write_all(&request)?;
    stream.flush()?;
    let reply = match IdentityReply::read_frame(&mut stream, MAX_SNAPSHOT_BYTES) {
        Ok(reply) => reply,
        Err(IdentityWireError::Rejected(message)) => {
            return Err(format!("identity authorization rejected: {message}").into());
        }
        Err(error) => return Err(error.into()),
    };
    if !reply.verify(&selection.key) {
        return Err("identity reply authentication failed".into());
    }
    if reply.command != command {
        return Err("identity reply command mismatch".into());
    }
    if reply.identity != selection.name {
        return Err("identity reply identity mismatch".into());
    }
    if validate_identity_name(&reply.role, 32).is_err() {
        return Err("invalid role in identity reply".into());
    }
    if reply.nonce == 0 {
        return Err("invalid identity reply nonce".into());
    }
    watermark.check(reply.nonce)?;
    let inner = reply.inner.clone();
    Ok(IdentityReplyData { reply, inner })
}

fn identity_retryable(error: &(dyn std::error::Error + 'static)) -> bool {
    error
        .downcast_ref::<IdentityWireError>()
        .is_some_and(|error| matches!(error, IdentityWireError::Io(_)))
        || error.downcast_ref::<std::io::Error>().is_some()
}

fn parse_inner_scope<'a>(
    inner: &'a [u8],
    header: [u8; 5],
    session_id: u64,
    label: &str,
) -> Result<(u64, &'a [u8])> {
    if inner.len() < 5 + 16 || inner[..5] != header {
        return Err(format!("unexpected {label} reply header").into());
    }
    let mut cursor = &inner[5..];
    let scope = ScopedCommandRequest::read(&mut cursor)?;
    if scope.session_id != session_id || session_id == 0 {
        return Err("replication session mismatch".into());
    }
    if scope.epoch == 0 {
        return Err("invalid server epoch".into());
    }
    Ok((scope.epoch, cursor))
}

fn persist_identity_progress(
    epoch_state: &mut ClientEpoch,
    watermark: &mut PersistentWatermark,
    reply: &IdentityReply,
    server_epoch: u64,
) -> Result<()> {
    if server_epoch < epoch_state.epoch() {
        return Err(format!(
            "stale server epoch {server_epoch}; persisted client epoch is {}",
            epoch_state.epoch()
        )
        .into());
    }
    epoch_state.accept(server_epoch)?;
    watermark.accept(reply.nonce)?;
    Ok(())
}

fn identity_watch_once(
    client: &tls::Client,
    selection: &ClientIdentitySelection,
    receiver: &ReplicationClient,
    watermark: &mut PersistentWatermark,
    epoch_state: &mut ClientEpoch,
    session_id: u64,
) -> Result<(WatchReply, ReplicationClient)> {
    let body = encode_baseline_body(receiver.request_scoped().baseline)?;
    let data = identity_round_trip(
        client,
        selection,
        watermark,
        epoch_state,
        session_id,
        IdentityCommand::Snapshot,
        &body,
    )?;
    let mut cursor = data.inner.as_slice();
    let snapshot = ScopedSnapshotReply::read_frame(&mut cursor, MAX_SNAPSHOT_BYTES)
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
    if !cursor.is_empty() {
        return Err("trailing identity snapshot reply bytes".into());
    }
    if snapshot.session_id != session_id {
        return Err("replication session mismatch".into());
    }
    let kind = update_kind(&snapshot.update);
    let mut staged = receiver.clone();
    staged.accept_scoped(snapshot)?;
    let server_epoch = staged.epoch();
    persist_identity_progress(epoch_state, watermark, &data.reply, server_epoch)?;
    let state = staged.confirmed().ok_or("no authoritative state")?;
    Ok((
        WatchReply {
            kind,
            tick: state.tick,
            crc32c: state.state_crc32c,
            objects: state.document.objects.len(),
        },
        staged,
    ))
}

fn identity_watch(
    client: &tls::Client,
    selection: &ClientIdentitySelection,
    watermark: &mut PersistentWatermark,
    epoch_state: &mut ClientEpoch,
    count: usize,
    interval_ms: u64,
) -> Result<()> {
    if !(1..=36000).contains(&count) || interval_ms > 60_000 {
        return Err("invalid watch count or interval".into());
    }
    let explicit = client_session_override()?;
    let mut session_id = identity_session_id(explicit);
    let mut receiver = ReplicationClient::with_session(session_id)?;
    for i in 0..count {
        if i != 0 {
            std::thread::sleep(Duration::from_millis(interval_ms));
        }
        let mut attempts = 0_usize;
        let (reply, staged) = loop {
            attempts += 1;
            match identity_watch_once(
                client,
                selection,
                &receiver,
                watermark,
                epoch_state,
                session_id,
            ) {
                Ok(value) => break value,
                Err(error) if identity_retryable(error.as_ref()) && attempts < WATCH_ATTEMPTS => {
                    std::thread::sleep(WATCH_RETRY_DELAY);
                    session_id = identity_session_id(explicit);
                    receiver = ReplicationClient::with_session(session_id)?;
                }
                Err(error) => return Err(error),
            }
        };
        receiver = staged;
        println!(
            "{}",
            serde_json::json!({"tick":reply.tick,"crc32c":reply.crc32c,
            "objects":reply.objects,"kind":reply.kind})
        );
    }
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "one identity CLI dispatcher covers all authorized remote commands"
)]
fn run_identity(
    client: &tls::Client,
    directory: &Path,
    selection: ClientIdentitySelection,
    tail: &[OsString],
) -> Result<()> {
    let [command, rest @ ..] = tail else {
        return Err(USAGE.into());
    };
    let prefix = format!("identity.{}.", selection.name);
    let watermark_path = directory.join(format!("{prefix}watermark"));
    let epoch_path = directory.join(format!("{prefix}epoch"));
    let mut watermark = PersistentWatermark::load(&watermark_path, &selection.key)?;
    let mut epoch_state = ClientEpoch::load_path(&epoch_path, Some(&selection.key))?;
    let explicit = client_session_override()?;
    match (text(command)?, rest) {
        ("watch", [count, interval]) => {
            let count = text(count)?.parse()?;
            let interval = text(interval)?.parse()?;
            identity_watch(
                client,
                &selection,
                &mut watermark,
                &mut epoch_state,
                count,
                interval,
            )?;
        }
        ("send", [number, key]) => {
            let sequence: u64 = text(number)?.parse()?;
            let key_byte = input_key_byte(text(key)?)?;
            let session_id = identity_session_id(explicit);
            let mut body = [0u8; 9];
            body[..8].copy_from_slice(&sequence.to_be_bytes());
            body[8] = key_byte;
            let data = identity_round_trip(
                client,
                &selection,
                &watermark,
                &epoch_state,
                session_id,
                IdentityCommand::SequencedInput,
                &body,
            )?;
            let (server_epoch, inner) = parse_inner_scope(
                &data.inner,
                SCOPED_SEQUENCED_INPUT_ACK_HEADER,
                session_id,
                "input ack",
            )?;
            if inner.len() != 8 {
                return Err("invalid input acknowledgement length".into());
            }
            let accepted = u64::from_be_bytes(inner.try_into().map_err(|_| "invalid ack bytes")?);
            if accepted != sequence || sequence == 0 {
                return Err("input acknowledgement mismatch".into());
            }
            persist_identity_progress(&mut epoch_state, &mut watermark, &data.reply, server_epoch)?;
            println!("{}", serde_json::json!({"accepted":accepted}));
        }
        ("applied", []) => {
            let session_id = identity_session_id(explicit);
            let data = identity_round_trip(
                client,
                &selection,
                &watermark,
                &epoch_state,
                session_id,
                IdentityCommand::Applied,
                &[],
            )?;
            let (server_epoch, inner) = parse_inner_scope(
                &data.inner,
                SCOPED_APPLIED_INPUT_REPLY_HEADER,
                session_id,
                "applied input",
            )?;
            if inner.len() != 16 {
                return Err("invalid applied input reply length".into());
            }
            let sequence =
                u64::from_be_bytes(inner[..8].try_into().map_err(|_| "invalid applied bytes")?);
            let applied =
                u64::from_be_bytes(inner[8..].try_into().map_err(|_| "invalid applied tick")?);
            if (sequence == 0) != (applied == 0) {
                return Err("applied input acknowledgement mismatch".into());
            }
            persist_identity_progress(&mut epoch_state, &mut watermark, &data.reply, server_epoch)?;
            println!(
                "{}",
                serde_json::json!({"sequence":sequence,"applied":applied})
            );
        }
        ("save", [destination]) => {
            let session_id = identity_session_id(explicit);
            let data = identity_round_trip(
                client,
                &selection,
                &watermark,
                &epoch_state,
                session_id,
                IdentityCommand::Save,
                &[],
            )?;
            let (server_epoch, inner) = parse_inner_scope(
                &data.inner,
                SCOPED_CHECKPOINT_REPLY_HEADER,
                session_id,
                "checkpoint",
            )?;
            if inner.len() < 8 + 8 + 8 + 4 {
                return Err("invalid checkpoint reply length".into());
            }
            let tick = u64::from_be_bytes(inner[..8].try_into().map_err(|_| "invalid tick")?);
            let sequence =
                u64::from_be_bytes(inner[8..16].try_into().map_err(|_| "invalid sequence")?);
            let applied = u64::from_be_bytes(
                inner[16..24]
                    .try_into()
                    .map_err(|_| "invalid applied tick")?,
            );
            let size = usize::try_from(u32::from_be_bytes(
                inner[24..28].try_into().map_err(|_| "invalid size")?,
            ))
            .map_err(|_| "invalid checkpoint size")?;
            let bytes = inner
                .get(28..28 + size)
                .ok_or("truncated checkpoint payload")?;
            if 28 + size != inner.len() {
                return Err("trailing checkpoint payload bytes".into());
            }
            let slot =
                voxy_player::desktop::save::Slot::<voxy_editor::EditorCamera>::decode(bytes)?;
            if slot.ticks != tick || applied > tick || (sequence == 0) != (applied == 0) {
                return Err("checkpoint tick and input acknowledgement disagree".into());
            }
            persist_identity_progress(&mut epoch_state, &mut watermark, &data.reply, server_epoch)?;
            voxy_assets::save_atomic_new_file(Path::new(destination), bytes, MAX_SNAPSHOT_BYTES)?;
            println!(
                "{}",
                serde_json::json!({"tick":tick,"sequence":sequence,"applied":applied,
                "blake3":blake3::hash(bytes).to_string(),"bytes":bytes.len(),"scene":slot.scene_path})
            );
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn input_key_byte(key: &str) -> Result<u8> {
    match key {
        "left" => Ok(0),
        "right" => Ok(1),
        "jump" => Ok(2),
        _ => Err(USAGE.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use voxy_scene::verify_scoped_record_tag;
    use voxy_scene::{
        AUTHENTICATED_APPLIED_INPUT_HEADER, AUTHENTICATED_HEADER, AUTHENTICATED_INPUT_ACK_HEADER,
        ReplicationServer, SceneDocument, ScopedRecord, ScopedRequest, ScopedSnapshotReply,
        SnapshotBaseline, TickSnapshot, write_authenticated_record, write_scoped_record,
    };

    fn server() -> ReplicationServer {
        let mut server = ReplicationServer::new(4, 1024);
        for tick in 1..=2 {
            server
                .publish(
                    TickSnapshot::from_document(
                        tick,
                        SceneDocument {
                            version: 1,
                            objects: Vec::new(),
                        },
                    )
                    .unwrap(),
                )
                .unwrap();
        }
        server
    }

    fn authenticated_frame(reply: &AuthenticatedReply) -> Vec<u8> {
        let mut bytes = Vec::new();
        reply.write_frame(&mut bytes, MAX_SNAPSHOT_BYTES).unwrap();
        bytes
    }

    fn temp_watermark_path(name: &str) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "voxy-remote-watermark-{}-{unique}-{name}",
            std::process::id()
        ))
    }

    fn cleanup_watermark(path: &std::path::Path) {
        let _ = std::fs::remove_file(path);
        let mut lock = path.as_os_str().to_os_string();
        lock.push(".lock");
        let _ = std::fs::remove_file(lock);
    }

    #[test]
    fn authenticated_watch_accepts_frames_and_rejects_replay_tamper_and_wrong_key() {
        let key = ReplicationKey::from_bytes([9; 32]);
        let other = ReplicationKey::from_bytes([10; 32]);
        let server = server();
        let mut receiver = ReplicationClient::new();
        let watermark_path = temp_watermark_path("watch");
        let mut watermark = PersistentWatermark::load(&watermark_path, &key).unwrap();
        let full = server
            .reply_authenticated(receiver.request(), 1, &key)
            .unwrap();
        assert!(matches!(&full.update, SnapshotUpdate::Full(_)));
        let full_bytes = authenticated_frame(&full);

        let reply = read_watch_reply(
            &mut Cursor::new(full_bytes.clone()),
            &mut receiver,
            Some(&key),
            Some(&mut watermark),
        )
        .unwrap();
        assert_eq!(reply.kind, "full");
        assert_eq!(reply.tick, 2);
        assert_eq!(reply.objects, 0);
        assert_eq!(receiver.last_nonce(), Some(1));
        assert_eq!(watermark.last(), Some(1));
        let stored = std::fs::read(&watermark_path).unwrap();

        let replay = read_watch_reply(
            &mut Cursor::new(full_bytes.clone()),
            &mut receiver,
            Some(&key),
            Some(&mut watermark),
        );
        let error = replay.err().unwrap().to_string();
        assert!(error.contains("replay"), "unexpected error: {error}");
        assert_eq!(receiver.last_nonce(), Some(1));
        assert_eq!(watermark.last(), Some(1));
        assert_eq!(std::fs::read(&watermark_path).unwrap(), stored);

        let wrong_path = temp_watermark_path("watch-wrong");
        let mut wrong_watermark = PersistentWatermark::load(&wrong_path, &other).unwrap();
        let wrong = read_watch_reply(
            &mut Cursor::new(full_bytes.clone()),
            &mut ReplicationClient::new(),
            Some(&other),
            Some(&mut wrong_watermark),
        );
        let error = wrong.err().unwrap().to_string();
        assert!(
            error.contains("authentication"),
            "unexpected error: {error}"
        );
        assert_eq!(wrong_watermark.last(), None);
        cleanup_watermark(&wrong_path);

        let mut tampered = full_bytes;
        tampered[AUTHENTICATED_HEADER.len() + 8] ^= 0x80;
        let tampered = read_watch_reply(
            &mut Cursor::new(tampered),
            &mut ReplicationClient::new(),
            Some(&key),
            Some(&mut watermark),
        );
        let error = tampered.err().unwrap().to_string();
        assert!(
            error.contains("authentication"),
            "unexpected error: {error}"
        );
        assert_eq!(watermark.last(), Some(1));
        assert_eq!(std::fs::read(&watermark_path).unwrap(), stored);

        let unchanged = server
            .reply_authenticated(receiver.request(), 2, &key)
            .unwrap();
        assert!(matches!(&unchanged.update, SnapshotUpdate::UpToDate));
        let reply = read_watch_reply(
            &mut Cursor::new(authenticated_frame(&unchanged)),
            &mut receiver,
            Some(&key),
            Some(&mut watermark),
        )
        .unwrap();
        assert_eq!(reply.kind, "unchanged");
        assert_eq!(reply.tick, 2);
        assert_eq!(receiver.last_nonce(), Some(2));
        assert_eq!(watermark.last(), Some(2));
        cleanup_watermark(&watermark_path);
    }

    #[test]
    fn legacy_watch_path_keeps_accepting_plain_frames() {
        let server = server();
        let mut receiver = ReplicationClient::new();
        let full = server.reply(receiver.request()).unwrap();
        let mut bytes = Vec::new();
        full.write_frame(&mut bytes, MAX_SNAPSHOT_BYTES).unwrap();
        let reply = read_watch_reply(&mut Cursor::new(bytes), &mut receiver, None, None).unwrap();
        assert_eq!(reply.kind, "full");
        assert_eq!(reply.tick, 2);

        let unchanged = server.reply(receiver.request()).unwrap();
        let mut bytes = Vec::new();
        unchanged
            .write_frame(&mut bytes, MAX_SNAPSHOT_BYTES)
            .unwrap();
        let reply = read_watch_reply(&mut Cursor::new(bytes), &mut receiver, None, None).unwrap();
        assert_eq!(reply.kind, "unchanged");
        assert_eq!(reply.tick, 2);
        assert_eq!(receiver.last_nonce(), None);
    }

    #[test]
    fn legacy_watch_watermark_failure_does_not_commit_receiver_state() {
        let key = key();
        let server = server();
        let path = temp_watermark_path("watch-write-fail");
        let mut receiver = ReplicationClient::new();
        let mut watermark = PersistentWatermark::load(&path, &key).unwrap();
        let reply = server
            .reply_authenticated(receiver.request(), 60, &key)
            .unwrap();
        let mut lock = path.as_os_str().to_os_string();
        lock.push(".lock");
        std::fs::create_dir(&lock).unwrap();
        let error = read_watch_reply(
            &mut Cursor::new(authenticated_frame(&reply)),
            &mut receiver,
            Some(&key),
            Some(&mut watermark),
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("lock"),
            "unexpected error: {error}"
        );
        // Persistence failed before the staged receiver was committed.
        assert_eq!(receiver.confirmed(), None);
        assert_eq!(receiver.last_nonce(), None);
        assert_eq!(watermark.last(), None);
        assert!(!path.exists());
        std::fs::remove_dir(&lock).unwrap();
        cleanup_watermark(&path);
    }

    #[test]
    fn persistent_watch_watermark_rejects_replay_across_invocations() {
        let key = key();
        let server = server();
        let path = temp_watermark_path("watch-replay");

        let mut first_receiver = ReplicationClient::new();
        let reply = server
            .reply_authenticated(first_receiver.request(), 50, &key)
            .unwrap();
        let frame = authenticated_frame(&reply);
        let mut first_watermark = PersistentWatermark::load(&path, &key).unwrap();
        read_watch_reply(
            &mut Cursor::new(frame.clone()),
            &mut first_receiver,
            Some(&key),
            Some(&mut first_watermark),
        )
        .unwrap();
        assert_eq!(first_watermark.last(), Some(50));
        let stored = std::fs::read(&path).unwrap();
        drop(first_watermark);

        // Second process invocation: fresh receiver, reloaded watermark.
        let mut replay_receiver = ReplicationClient::new();
        let mut replay_watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert_eq!(replay_watermark.last(), Some(50));
        let error = read_watch_reply(
            &mut Cursor::new(frame),
            &mut replay_receiver,
            Some(&key),
            Some(&mut replay_watermark),
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "unexpected error: {error}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), stored);
        assert_eq!(replay_watermark.last(), Some(50));

        // A fresh higher-nonce reply succeeds in a later invocation.
        let mut fresh_receiver = ReplicationClient::new();
        let fresh = server
            .reply_authenticated(fresh_receiver.request(), 51, &key)
            .unwrap();
        let mut fresh_watermark = PersistentWatermark::load(&path, &key).unwrap();
        read_watch_reply(
            &mut Cursor::new(authenticated_frame(&fresh)),
            &mut fresh_receiver,
            Some(&key),
            Some(&mut fresh_watermark),
        )
        .unwrap();
        assert_eq!(fresh_watermark.last(), Some(51));
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(51)
        );
        cleanup_watermark(&path);
    }

    fn key() -> ReplicationKey {
        ReplicationKey::from_bytes([0x4f; 32])
    }

    fn record(
        kind: AuthenticatedRecordKind,
        prefix: &[u8],
        nonce: u64,
        payload: &[u8],
        key: &ReplicationKey,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_authenticated_record(
            &mut bytes,
            kind,
            prefix,
            nonce,
            payload,
            key,
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();
        bytes
    }

    fn raw_record(
        header: [u8; 5],
        prefix: &[u8],
        nonce: u64,
        tag: &[u8; 32],
        payload: &[u8],
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&header);
        bytes.extend_from_slice(prefix);
        bytes.extend_from_slice(&nonce.to_be_bytes());
        bytes.extend_from_slice(tag);
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    fn input_ack_frame(sequence: u64, nonce: u64, key: &ReplicationKey) -> Vec<u8> {
        record(
            AuthenticatedRecordKind::InputAck,
            &sequence.to_be_bytes(),
            nonce,
            &[],
            key,
        )
    }

    fn applied_frame(sequence: u64, tick: u64, nonce: u64, key: &ReplicationKey) -> Vec<u8> {
        let mut prefix = [0; 16];
        prefix[..8].copy_from_slice(&sequence.to_be_bytes());
        prefix[8..].copy_from_slice(&tick.to_be_bytes());
        record(
            AuthenticatedRecordKind::AppliedInput,
            &prefix,
            nonce,
            &[],
            key,
        )
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers keyed and legacy ack/applied framing, tamper, replay and domain rules"
    )]
    fn keyed_send_and_applied_replies_verify_and_reject_tamper_replay_and_legacy() {
        let key = key();
        let other = ReplicationKey::from_bytes([0x50; 32]);

        let bytes = input_ack_frame(5, 100, &key);
        assert!(bytes.starts_with(&AUTHENTICATED_INPUT_ACK_HEADER));
        let mut watermark = NonceWatermark::new();
        assert_eq!(
            read_input_ack(&mut bytes.as_slice(), Some(&key), &mut watermark).unwrap(),
            5
        );
        assert_eq!(watermark.last(), Some(100));
        let error = read_input_ack(&mut bytes.as_slice(), Some(&key), &mut watermark).unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "unexpected replay error: {error}"
        );
        assert!(
            read_input_ack(
                &mut bytes.as_slice(),
                Some(&other),
                &mut NonceWatermark::new()
            )
            .is_err()
        );
        let mut tampered = bytes.clone();
        tampered[AUTHENTICATED_HEADER.len()] ^= 0x01;
        assert!(
            read_input_ack(
                &mut tampered.as_slice(),
                Some(&key),
                &mut NonceWatermark::new()
            )
            .is_err()
        );
        let mut tampered = bytes.clone();
        let tag_offset =
            AUTHENTICATED_HEADER.len() + AuthenticatedRecordKind::InputAck.prefix_len() + 8;
        tampered[tag_offset] ^= 0x80;
        assert!(
            read_input_ack(
                &mut tampered.as_slice(),
                Some(&key),
                &mut NonceWatermark::new()
            )
            .is_err()
        );
        for cut in 0..bytes.len() {
            let mut reader = &bytes[..cut];
            assert!(
                read_input_ack(&mut reader, Some(&key), &mut NonceWatermark::new()).is_err(),
                "truncated input ack at {cut} must fail"
            );
        }
        assert!(
            read_input_ack(
                &mut bytes.as_slice(),
                Some(&key),
                &mut NonceWatermark::new()
            )
            .is_ok()
        );

        // Non-empty payloads are rejected even when the tag is valid.
        let prefix = 5u64.to_be_bytes();
        let signed = key
            .sign_record(AuthenticatedRecordKind::InputAck, 101, &prefix, b"x")
            .unwrap();
        let raw = raw_record(
            AUTHENTICATED_INPUT_ACK_HEADER,
            &prefix,
            101,
            &signed.tag,
            b"x",
        );
        assert!(
            read_input_ack(&mut raw.as_slice(), Some(&key), &mut NonceWatermark::new()).is_err()
        );
        let mut empty_payload = Vec::new();
        assert!(
            write_authenticated_record(
                &mut empty_payload,
                AuthenticatedRecordKind::InputAck,
                &prefix,
                1,
                b"x",
                &key,
                MAX_SNAPSHOT_BYTES
            )
            .is_err()
        );

        let mut legacy_ack = SEQUENCED_INPUT_HEADER.to_vec();
        legacy_ack.extend_from_slice(&5u64.to_be_bytes());
        assert_eq!(
            read_input_ack(&mut legacy_ack.as_slice(), None, &mut NonceWatermark::new()).unwrap(),
            5
        );
        assert!(
            read_input_ack(
                &mut legacy_ack.as_slice(),
                Some(&key),
                &mut NonceWatermark::new()
            )
            .is_err()
        );
        assert!(read_input_ack(&mut bytes.as_slice(), None, &mut NonceWatermark::new()).is_err());

        let bytes = applied_frame(5, 40, 102, &key);
        assert!(bytes.starts_with(&AUTHENTICATED_APPLIED_INPUT_HEADER));
        let mut watermark = NonceWatermark::new();
        assert_eq!(
            read_applied_input(&mut bytes.as_slice(), Some(&key), &mut watermark).unwrap(),
            (5, 40)
        );
        let error =
            read_applied_input(&mut bytes.as_slice(), Some(&key), &mut watermark).unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "unexpected applied replay error: {error}"
        );
        let mut tampered = bytes.clone();
        tampered[AUTHENTICATED_HEADER.len()] ^= 0x01;
        assert!(
            read_applied_input(
                &mut tampered.as_slice(),
                Some(&key),
                &mut NonceWatermark::new()
            )
            .is_err()
        );
        let mut tampered = bytes.clone();
        tampered[AUTHENTICATED_HEADER.len() + 8] ^= 0x01;
        assert!(
            read_applied_input(
                &mut tampered.as_slice(),
                Some(&key),
                &mut NonceWatermark::new()
            )
            .is_err()
        );
        assert!(
            read_applied_input(
                &mut bytes.as_slice(),
                Some(&other),
                &mut NonceWatermark::new()
            )
            .is_err()
        );

        let mut legacy_applied = APPLIED_INPUT_HEADER.to_vec();
        legacy_applied.extend_from_slice(&5u64.to_be_bytes());
        legacy_applied.extend_from_slice(&40u64.to_be_bytes());
        assert_eq!(
            read_applied_input(
                &mut legacy_applied.as_slice(),
                None,
                &mut NonceWatermark::new()
            )
            .unwrap(),
            (5, 40)
        );
        assert!(
            read_applied_input(
                &mut legacy_applied.as_slice(),
                Some(&key),
                &mut NonceWatermark::new()
            )
            .is_err()
        );
        assert!(
            read_applied_input(&mut bytes.as_slice(), None, &mut NonceWatermark::new()).is_err()
        );
    }

    #[test]
    fn persistent_watermark_rejects_replayed_send_and_keeps_legacy_untouched() {
        let key = key();
        let path = temp_watermark_path("ack-replay");
        let ack_bytes = input_ack_frame(5, 300, &key);
        let mut watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert_eq!(
            accept_input_ack(
                &mut ack_bytes.as_slice(),
                5,
                Some(&key),
                Some(&mut watermark)
            )
            .unwrap(),
            5
        );
        assert_eq!(watermark.last(), Some(300));
        let stored = std::fs::read(&path).unwrap();
        drop(watermark);

        let mut replay_watermark = PersistentWatermark::load(&path, &key).unwrap();
        let error = accept_input_ack(
            &mut ack_bytes.as_slice(),
            5,
            Some(&key),
            Some(&mut replay_watermark),
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "unexpected error: {error}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), stored);
        assert_eq!(replay_watermark.last(), Some(300));

        let fresh = input_ack_frame(5, 301, &key);
        let mut fresh_watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert_eq!(
            accept_input_ack(
                &mut fresh.as_slice(),
                5,
                Some(&key),
                Some(&mut fresh_watermark)
            )
            .unwrap(),
            5
        );
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(301)
        );

        // Validation and authentication failures never advance the file.
        let before = std::fs::read(&path).unwrap();
        let mismatch = input_ack_frame(6, 302, &key);
        let mut mismatch_watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert!(
            accept_input_ack(
                &mut mismatch.as_slice(),
                5,
                Some(&key),
                Some(&mut mismatch_watermark)
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(mismatch_watermark.last(), Some(301));
        let mut tampered = input_ack_frame(5, 303, &key);
        let tag_offset =
            AUTHENTICATED_HEADER.len() + AuthenticatedRecordKind::InputAck.prefix_len() + 8;
        tampered[tag_offset] ^= 0x80;
        let mut tampered_watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert!(
            accept_input_ack(
                &mut tampered.as_slice(),
                5,
                Some(&key),
                Some(&mut tampered_watermark)
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(tampered_watermark.last(), Some(301));

        // Keyed commands fail closed without a persistent watermark; legacy ignores it.
        assert!(accept_input_ack(&mut fresh.as_slice(), 5, Some(&key), None).is_err());
        let mut legacy_ack = SEQUENCED_INPUT_HEADER.to_vec();
        legacy_ack.extend_from_slice(&5u64.to_be_bytes());
        assert_eq!(
            accept_input_ack(&mut legacy_ack.as_slice(), 5, None, None).unwrap(),
            5
        );
        cleanup_watermark(&path);
    }

    #[test]
    fn persistent_watermark_rejects_replayed_applied_and_keeps_legacy_untouched() {
        let key = key();
        let path = temp_watermark_path("applied-replay");
        let applied_bytes = applied_frame(5, 40, 400, &key);
        let mut watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert_eq!(
            accept_applied_input(
                &mut applied_bytes.as_slice(),
                Some(&key),
                Some(&mut watermark)
            )
            .unwrap(),
            (5, 40)
        );
        assert_eq!(watermark.last(), Some(400));
        let stored = std::fs::read(&path).unwrap();
        drop(watermark);

        let mut replay_watermark = PersistentWatermark::load(&path, &key).unwrap();
        let error = accept_applied_input(
            &mut applied_bytes.as_slice(),
            Some(&key),
            Some(&mut replay_watermark),
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "unexpected error: {error}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), stored);
        assert_eq!(replay_watermark.last(), Some(400));

        let fresh = applied_frame(5, 40, 401, &key);
        let mut fresh_watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert_eq!(
            accept_applied_input(
                &mut fresh.as_slice(),
                Some(&key),
                Some(&mut fresh_watermark)
            )
            .unwrap(),
            (5, 40)
        );
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(401)
        );

        // Inconsistent keyed prefix is rejected and does not advance the watermark.
        let before = std::fs::read(&path).unwrap();
        let inconsistent = applied_frame(1, 0, 402, &key);
        let mut inconsistent_watermark = PersistentWatermark::load(&path, &key).unwrap();
        assert!(
            accept_applied_input(
                &mut inconsistent.as_slice(),
                Some(&key),
                Some(&mut inconsistent_watermark)
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert_eq!(inconsistent_watermark.last(), Some(401));

        assert!(accept_applied_input(&mut fresh.as_slice(), Some(&key), None).is_err());
        let mut legacy_applied = APPLIED_INPUT_HEADER.to_vec();
        legacy_applied.extend_from_slice(&5u64.to_be_bytes());
        legacy_applied.extend_from_slice(&40u64.to_be_bytes());
        assert_eq!(
            accept_applied_input(&mut legacy_applied.as_slice(), None, None).unwrap(),
            (5, 40)
        );
        cleanup_watermark(&path);
    }

    fn temp_client_dir(name: &str) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voxy-remote-client-{}-{unique}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn scoped_server(epoch: u64) -> ReplicationServer {
        let mut server = ReplicationServer::with_epoch(4, 1024, epoch);
        for tick in 1..=2 {
            server
                .publish(
                    TickSnapshot::from_document(
                        tick,
                        SceneDocument {
                            version: 1,
                            objects: Vec::new(),
                        },
                    )
                    .unwrap(),
                )
                .unwrap();
        }
        server
    }

    #[test]
    fn scoped_watch_reply_accepts_unkeyed_keyed_and_rejects_wrong_session_or_epoch() {
        let key = key();
        let server = scoped_server(7);

        let mut receiver = ReplicationClient::new();
        let request = receiver.request_scoped();
        let update = server.reply_scoped(&request).unwrap();
        let mut bytes = Vec::new();
        ScopedSnapshotReply {
            session_id: request.session_id,
            epoch: 7,
            update,
        }
        .write_frame(&mut bytes, MAX_SNAPSHOT_BYTES)
        .unwrap();
        let (reply, nonce) =
            read_scoped_watch_reply(&mut bytes.as_slice(), &mut receiver, None).unwrap();
        assert_eq!(reply.kind, "full");
        assert_eq!(reply.tick, 2);
        assert_eq!(nonce, None);
        assert_eq!(receiver.epoch(), 7);

        let mut keyed = ReplicationClient::new();
        let request = keyed.request_scoped();
        let authenticated = server
            .reply_authenticated_scoped(&request, 10, &key)
            .unwrap();
        let mut bytes = Vec::new();
        authenticated
            .write_frame(&mut bytes, MAX_SNAPSHOT_BYTES)
            .unwrap();
        let (reply, nonce) =
            read_scoped_watch_reply(&mut bytes.as_slice(), &mut keyed, Some(&key)).unwrap();
        assert_eq!(reply.kind, "full");
        assert_eq!(reply.tick, 2);
        assert_eq!(nonce, Some(10));
        assert_eq!(keyed.epoch(), 7);
        assert_eq!(keyed.last_nonce(), Some(10));

        // A valid reply for another session is rejected without state change.
        let mut wrong = ReplicationClient::new();
        let request = wrong.request_scoped();
        let update = server.reply_scoped(&request).unwrap();
        let mut bytes = Vec::new();
        ScopedSnapshotReply {
            session_id: request.session_id.wrapping_add(1),
            epoch: 7,
            update,
        }
        .write_frame(&mut bytes, MAX_SNAPSHOT_BYTES)
        .unwrap();
        let error = read_scoped_watch_reply(&mut bytes.as_slice(), &mut wrong, None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("session mismatch"), "{error}");
        assert_eq!(wrong.epoch(), 0);
        assert!(wrong.confirmed().is_none());

        // Once epoch 7 is accepted, an old-epoch (6) frame with a higher tick
        // is rejected and leaves the client on epoch 7/tick 2.
        let mut old = ReplicationServer::with_epoch(4, 1024, 6);
        old.publish(
            TickSnapshot::from_document(
                100,
                SceneDocument {
                    version: 1,
                    objects: Vec::new(),
                },
            )
            .unwrap(),
        )
        .unwrap();
        let stale_request = ScopedRequest {
            session_id: receiver.session_id(),
            epoch: 6,
            baseline: SnapshotBaseline::Full,
        };
        let update = old.reply_scoped(&stale_request).unwrap();
        let mut bytes = Vec::new();
        ScopedSnapshotReply {
            session_id: receiver.session_id(),
            epoch: 6,
            update,
        }
        .write_frame(&mut bytes, MAX_SNAPSHOT_BYTES)
        .unwrap();
        let error = read_scoped_watch_reply(&mut bytes.as_slice(), &mut receiver, None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("stale server epoch"), "{error}");
        assert_eq!(receiver.epoch(), 7);
        assert_eq!(receiver.confirmed().map(|snapshot| snapshot.tick), Some(2));
    }

    #[test]
    fn client_epoch_file_persists_monotonic_epoch_and_rejects_tamper() {
        let key = key();
        let other = ReplicationKey::from_bytes([0x50; 32]);
        let dir = temp_client_dir("keyed-epoch");
        let epoch_path = dir.join(EPOCH_FILE);
        let mut epoch = ClientEpoch::load(&dir, Some(&key)).unwrap();
        assert_eq!(epoch.epoch(), 0);
        epoch.accept(5).unwrap();
        assert_eq!(epoch.epoch(), 5);
        let stored = std::fs::read(&epoch_path).unwrap();
        assert_eq!(stored.len(), EPOCH_MAGIC.len() + 8 + 32);
        assert_eq!(read_epoch_for_test(&epoch_path, &key), 5);

        let mut reloaded = ClientEpoch::load(&dir, Some(&key)).unwrap();
        assert_eq!(reloaded.epoch(), 5);
        reloaded.accept(5).unwrap();
        assert_eq!(std::fs::read(&epoch_path).unwrap(), stored);
        let error = reloaded.accept(4).unwrap_err().to_string();
        assert!(error.contains("stale server epoch"), "{error}");
        assert_eq!(std::fs::read(&epoch_path).unwrap(), stored);
        reloaded.accept(6).unwrap();
        assert_eq!(read_epoch_for_test(&epoch_path, &key), 6);

        let mut tampered = std::fs::read(&epoch_path).unwrap();
        *tampered.last_mut().unwrap() ^= 0x80;
        std::fs::write(&epoch_path, &tampered).unwrap();
        let error = ClientEpoch::load(&dir, Some(&key))
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("authentication"), "{error}");
        assert!(ClientEpoch::load(&dir, Some(&other)).is_err());
        let _ = std::fs::remove_dir_all(&dir);

        // Unkeyed epoch files use the same strict magic/length layout without
        // a tag and reject tampering or keyed/unkeyed mixups.
        let plain_dir = temp_client_dir("plain-epoch");
        let plain_path = plain_dir.join(EPOCH_FILE);
        let mut plain = ClientEpoch::load(&plain_dir, None).unwrap();
        assert_eq!(plain.epoch(), 0);
        plain.accept(9).unwrap();
        let plain_stored = std::fs::read(&plain_path).unwrap();
        assert_eq!(plain_stored.len(), EPOCH_MAGIC.len() + 8);
        assert_eq!(read_epoch_for_test(&plain_path, &key), 9);
        assert_eq!(ClientEpoch::load(&plain_dir, None).unwrap().epoch(), 9);
        assert!(ClientEpoch::load(&plain_dir, Some(&key)).is_err());
        let mut bad_magic = plain_stored.clone();
        bad_magic[0] ^= 0x01;
        std::fs::write(&plain_path, &bad_magic).unwrap();
        assert!(ClientEpoch::load(&plain_dir, None).is_err());
        let _ = std::fs::remove_dir_all(&plain_dir);
    }

    fn read_epoch_for_test(path: &std::path::Path, key: &ReplicationKey) -> u64 {
        let bytes = std::fs::read(path).unwrap();
        let body = bytes.strip_prefix(EPOCH_MAGIC).unwrap();
        let epoch_bytes: [u8; 8] = body[..8].try_into().unwrap();
        if body.len() == 40 {
            let tag: [u8; 32] = body[8..].try_into().unwrap();
            assert!(verify_scoped_record_tag(
                key,
                EPOCH_TAG_DOMAIN,
                0,
                &[],
                &epoch_bytes,
                &tag
            ));
        }
        u64::from_be_bytes(epoch_bytes)
    }

    fn scoped_record_frame(
        kind: AuthenticatedRecordKind,
        session_id: u64,
        epoch: u64,
        family: &[u8],
        payload: &[u8],
        nonce: u64,
        key: &ReplicationKey,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_scoped_record(
            &mut bytes,
            ScopedRecord {
                kind,
                session_id,
                epoch,
                family_prefix: family,
                payload,
            },
            nonce,
            key,
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();
        bytes
    }

    fn unkeyed_scope_frame(header: [u8; 5], session_id: u64, epoch: u64, body: &[u8]) -> Vec<u8> {
        let mut bytes = header.to_vec();
        ScopedCommandRequest { session_id, epoch }
            .write(&mut bytes)
            .unwrap();
        bytes.extend_from_slice(body);
        bytes
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers keyed/unkeyed scoped input acknowledgements, replay, session, epoch and tamper"
    )]
    fn scoped_input_ack_helpers_accept_and_reject_scope_epoch_replay_and_tamper() {
        let key = key();
        let dir = temp_client_dir("scoped-input-ack");
        let mut epoch_state = ClientEpoch::load(&dir, Some(&key)).unwrap();
        let watermark_path = dir.join("auth.watermark");
        let mut watermark = PersistentWatermark::load(&watermark_path, &key).unwrap();
        let accepted_family = 5u64.to_be_bytes();
        let frame = scoped_record_frame(
            AuthenticatedRecordKind::ScopedInputAck,
            42,
            9,
            &accepted_family,
            &[],
            100,
            &key,
        );
        assert_eq!(
            accept_scoped_input_ack(
                &mut frame.as_slice(),
                5,
                42,
                Some(&key),
                Some(&mut watermark),
                &mut epoch_state,
            )
            .unwrap(),
            5
        );
        assert_eq!(epoch_state.epoch(), 9);
        assert_eq!(watermark.last(), Some(100));
        let error = accept_scoped_input_ack(
            &mut frame.as_slice(),
            5,
            42,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
        )
        .unwrap_err();
        assert!(error.to_string().contains("replay"), "{error}");
        assert_eq!(watermark.last(), Some(100));

        let error = accept_scoped_input_ack(
            &mut frame.as_slice(),
            5,
            43,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
        )
        .unwrap_err();
        assert!(error.to_string().contains("session mismatch"), "{error}");

        let mut tampered = frame.clone();
        tampered[37] ^= 0x40;
        let error = accept_scoped_input_ack(
            &mut tampered.as_slice(),
            5,
            42,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "unexpected tamper error: {error}"
        );
        assert_eq!(watermark.last(), Some(100));

        // A fresh higher-nonce old-epoch frame is rejected as stale before any
        // persistent watermark advance.
        epoch_state.accept(10).unwrap();
        let stale = scoped_record_frame(
            AuthenticatedRecordKind::ScopedInputAck,
            42,
            9,
            &accepted_family,
            &[],
            101,
            &key,
        );
        let error = accept_scoped_input_ack(
            &mut stale.as_slice(),
            5,
            42,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
        )
        .unwrap_err();
        assert!(error.to_string().contains("stale server epoch"), "{error}");
        assert_eq!(watermark.last(), Some(100));
        let _ = std::fs::remove_dir_all(&dir);

        // Unkeyed scoped acknowledgement.
        let plain_dir = temp_client_dir("scoped-input-ack-plain");
        let mut plain_epoch = ClientEpoch::load(&plain_dir, None).unwrap();
        let plain = unkeyed_scope_frame(SCOPED_SEQUENCED_INPUT_ACK_HEADER, 42, 9, &accepted_family);
        assert_eq!(
            accept_scoped_input_ack(&mut plain.as_slice(), 5, 42, None, None, &mut plain_epoch,)
                .unwrap(),
            5
        );
        assert_eq!(plain_epoch.epoch(), 9);
        let error =
            accept_scoped_input_ack(&mut plain.as_slice(), 5, 43, None, None, &mut plain_epoch)
                .unwrap_err();
        assert!(error.to_string().contains("session mismatch"), "{error}");
        plain_epoch.accept(10).unwrap();
        let stale_plain =
            unkeyed_scope_frame(SCOPED_SEQUENCED_INPUT_ACK_HEADER, 42, 9, &accepted_family);
        let error = accept_scoped_input_ack(
            &mut stale_plain.as_slice(),
            5,
            42,
            None,
            None,
            &mut plain_epoch,
        )
        .unwrap_err();
        assert!(error.to_string().contains("stale server epoch"), "{error}");
        let _ = std::fs::remove_dir_all(&plain_dir);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers keyed/unkeyed scoped applied input, consistency, replay, session, epoch and tamper"
    )]
    fn scoped_applied_helpers_accept_and_reject_scope_epoch_replay_and_tamper() {
        let key = key();
        let dir = temp_client_dir("scoped-applied");
        let mut epoch_state = ClientEpoch::load(&dir, Some(&key)).unwrap();
        let watermark_path = dir.join("auth.watermark");
        let mut watermark = PersistentWatermark::load(&watermark_path, &key).unwrap();
        let mut family = [0u8; 16];
        family[..8].copy_from_slice(&5u64.to_be_bytes());
        family[8..].copy_from_slice(&40u64.to_be_bytes());
        let frame = scoped_record_frame(
            AuthenticatedRecordKind::ScopedAppliedInput,
            42,
            9,
            &family,
            &[],
            100,
            &key,
        );
        assert_eq!(
            accept_scoped_applied(
                &mut frame.as_slice(),
                42,
                Some(&key),
                Some(&mut watermark),
                &mut epoch_state,
            )
            .unwrap(),
            (5, 40)
        );
        assert_eq!(epoch_state.epoch(), 9);
        assert_eq!(watermark.last(), Some(100));
        let error = accept_scoped_applied(
            &mut frame.as_slice(),
            42,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
        )
        .unwrap_err();
        assert!(error.to_string().contains("replay"), "{error}");
        let error = accept_scoped_applied(
            &mut frame.as_slice(),
            43,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
        )
        .unwrap_err();
        assert!(error.to_string().contains("session mismatch"), "{error}");

        let mut tampered = frame.clone();
        tampered[37] ^= 0x40;
        assert!(
            accept_scoped_applied(
                &mut tampered.as_slice(),
                42,
                Some(&key),
                Some(&mut watermark),
                &mut epoch_state,
            )
            .is_err()
        );

        let mut inconsistent = [0u8; 16];
        inconsistent[..8].copy_from_slice(&5u64.to_be_bytes());
        let inconsistent_frame = scoped_record_frame(
            AuthenticatedRecordKind::ScopedAppliedInput,
            42,
            9,
            &inconsistent,
            &[],
            101,
            &key,
        );
        let error = accept_scoped_applied(
            &mut inconsistent_frame.as_slice(),
            42,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("applied input acknowledgement mismatch"),
            "{error}"
        );
        assert_eq!(watermark.last(), Some(100));

        epoch_state.accept(10).unwrap();
        let stale = scoped_record_frame(
            AuthenticatedRecordKind::ScopedAppliedInput,
            42,
            9,
            &family,
            &[],
            102,
            &key,
        );
        let error = accept_scoped_applied(
            &mut stale.as_slice(),
            42,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
        )
        .unwrap_err();
        assert!(error.to_string().contains("stale server epoch"), "{error}");
        assert_eq!(watermark.last(), Some(100));
        let _ = std::fs::remove_dir_all(&dir);

        let plain_dir = temp_client_dir("scoped-applied-plain");
        let mut plain_epoch = ClientEpoch::load(&plain_dir, None).unwrap();
        let plain = unkeyed_scope_frame(SCOPED_APPLIED_INPUT_REPLY_HEADER, 42, 9, &family);
        assert_eq!(
            accept_scoped_applied(&mut plain.as_slice(), 42, None, None, &mut plain_epoch,)
                .unwrap(),
            (5, 40)
        );
        assert_eq!(plain_epoch.epoch(), 9);
        let error = accept_scoped_applied(&mut plain.as_slice(), 43, None, None, &mut plain_epoch)
            .unwrap_err();
        assert!(error.to_string().contains("session mismatch"), "{error}");
        let inconsistent_plain =
            unkeyed_scope_frame(SCOPED_APPLIED_INPUT_REPLY_HEADER, 42, 9, &inconsistent);
        let error = accept_scoped_applied(
            &mut inconsistent_plain.as_slice(),
            42,
            None,
            None,
            &mut plain_epoch,
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("applied input acknowledgement mismatch"),
            "{error}"
        );
        plain_epoch.accept(10).unwrap();
        let stale_plain = unkeyed_scope_frame(SCOPED_APPLIED_INPUT_REPLY_HEADER, 42, 9, &family);
        let error = accept_scoped_applied(
            &mut stale_plain.as_slice(),
            42,
            None,
            None,
            &mut plain_epoch,
        )
        .unwrap_err();
        assert!(error.to_string().contains("stale server epoch"), "{error}");
        let _ = std::fs::remove_dir_all(&plain_dir);
    }
}
