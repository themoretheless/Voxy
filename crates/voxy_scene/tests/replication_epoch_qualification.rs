//! Epoch and client-session qualification for replication frames.
//!
//! Covers the additive scoped v2 protocol while keeping legacy v1 framing
//! untouched. Scoped requests carry a client session id and the client's last
//! accepted server epoch; scoped replies echo both and epoch changes force a
//! full snapshot. Keyed scoped records authenticate session/epoch in their
//! prefix. Tests exercise frame-level contracts, a residual regression (an old
//! epoch frame with a higher tick arriving after an epoch switch), legacy
//! compatibility, and a real loopback TCP full/delta/up-to-date/retry/
//! reconnect/epoch-change flow.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use voxy_scene::{
    AuthenticatedPredictionClient, ComponentRegistry, LEGACY_EPOCH, PersistentClientEpoch,
    PersistentWatermark, PredictionClient, ReplicationClient, ReplicationKey, ReplicationServer,
    SCOPED_AUTHENTICATED_PREDICTION_HEADER, SCOPED_AUTHENTICATED_SNAPSHOT_HEADER,
    SCOPED_PREDICTION_REQUEST_HEADER, SCOPED_SNAPSHOT_REPLY_HEADER, SCOPED_SNAPSHOT_REQUEST_HEADER,
    SceneDocument, SceneObject, ScopedAuthenticatedPredictionReply,
    ScopedAuthenticatedSnapshotReply, ScopedPredictionReply, ScopedRequest, ScopedRequestKind,
    ScopedSnapshotReply, SnapshotBaseline, SnapshotUpdate, TickSnapshot, state_anchor_path,
};

const MAX_BYTES: usize = 256 * 1024;
const READ_TIMEOUT: Duration = Duration::from_millis(500);

// Scoped wire layout offsets after the 5-byte header (used for tamper tests).
const SESSION_OFFSET: usize = 5;
const EPOCH_OFFSET: usize = 13;
const SCOPED_SNAPSHOT_TAG_OFFSET: usize = 29;
const SCOPED_PREDICTION_TAG_OFFSET: usize = 53;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpdateKind {
    Full,
    Delta,
    UpToDate,
}

fn update_kind(update: &SnapshotUpdate<'_>) -> UpdateKind {
    match update {
        SnapshotUpdate::Full(_) => UpdateKind::Full,
        SnapshotUpdate::Delta(_) => UpdateKind::Delta,
        SnapshotUpdate::UpToDate => UpdateKind::UpToDate,
    }
}

fn scene_document(tick: u64) -> SceneDocument {
    SceneDocument {
        version: 1,
        objects: vec![SceneObject {
            id: voxy_scene::ObjectId("player".into()),
            parent: None,
            name: "Player".into(),
            active: true,
            translation: [tick as f32, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: std::collections::BTreeMap::new(),
        }],
    }
}

fn snapshot(tick: u64) -> TickSnapshot {
    TickSnapshot::from_document(tick, scene_document(tick)).expect("valid snapshot")
}

fn key_from_seed(seed: u8) -> ReplicationKey {
    ReplicationKey::from_bytes([seed; 32])
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "voxy-replication-epoch-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("create epoch temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// In-memory duplex for frame-level exchange tests: reads from `read_bytes`,
/// captures writes in `written`.
struct MemoryDuplex {
    read_bytes: Vec<u8>,
    position: usize,
    written: Vec<u8>,
}

impl MemoryDuplex {
    fn new(read_bytes: Vec<u8>) -> Self {
        Self {
            read_bytes,
            position: 0,
            written: Vec::new(),
        }
    }
}

impl Read for MemoryDuplex {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.position >= self.read_bytes.len() {
            return Ok(0);
        }
        let count = buffer.len().min(self.read_bytes.len() - self.position);
        buffer[..count].copy_from_slice(&self.read_bytes[self.position..self.position + count]);
        self.position += count;
        Ok(count)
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

fn request_bytes(request: &ScopedRequest, kind: ScopedRequestKind) -> Vec<u8> {
    let mut bytes = Vec::new();
    match kind {
        ScopedRequestKind::Snapshot => request.write_snapshot_request(&mut bytes).unwrap(),
        ScopedRequestKind::Prediction => request.write_prediction_request(&mut bytes).unwrap(),
    }
    bytes
}

fn snapshot_reply_bytes(server: &ReplicationServer, request: &ScopedRequest) -> Vec<u8> {
    let update = server.reply_scoped(request).expect("scoped server reply");
    let reply = ScopedSnapshotReply {
        session_id: request.session_id,
        epoch: server.epoch(),
        update,
    };
    let mut bytes = Vec::new();
    reply.write_frame(&mut bytes, MAX_BYTES).unwrap();
    bytes
}

fn prediction_reply_bytes(
    server: &ReplicationServer,
    request: &ScopedRequest,
    applied: (u64, u64),
) -> Vec<u8> {
    let reply = server
        .prediction_reply_scoped(request, applied)
        .expect("scoped prediction reply");
    let mut bytes = Vec::new();
    reply.write_frame(&mut bytes, MAX_BYTES).unwrap();
    bytes
}

fn keyed_snapshot_reply_bytes(
    server: &ReplicationServer,
    request: &ScopedRequest,
    nonce: u64,
    key: &ReplicationKey,
) -> Vec<u8> {
    let reply = server
        .reply_authenticated_scoped(request, nonce, key)
        .expect("keyed scoped snapshot reply");
    let mut bytes = Vec::new();
    reply.write_frame(&mut bytes, MAX_BYTES).unwrap();
    bytes
}

fn keyed_prediction_reply_bytes(
    server: &ReplicationServer,
    request: &ScopedRequest,
    applied: (u64, u64),
    nonce: u64,
    key: &ReplicationKey,
) -> Vec<u8> {
    let reply = server
        .reply_authenticated_scoped_prediction(request, applied, nonce, key)
        .expect("keyed scoped prediction reply");
    let mut bytes = Vec::new();
    reply.write_frame(&mut bytes, MAX_BYTES).unwrap();
    bytes
}

fn flip(bytes: &mut [u8], offset: usize) {
    assert!(offset < bytes.len(), "tamper offset {offset} out of range");
    bytes[offset] ^= 0x40;
}

fn assert_persistent(path: &Path, key: &ReplicationKey, expected: Option<u64>) {
    assert_eq!(
        PersistentWatermark::load(path, key).unwrap().last(),
        expected
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one frame-level matrix covers unkeyed scoped full/delta/up-to-date, session/epoch rejection, epoch-change resync, stale higher-tick residual, reconnect and legacy v1 compatibility"
)]
fn unkeyed_scoped_snapshot_epoch_session_contract() {
    let mut server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    for tick in 1..=4 {
        server.publish(snapshot(tick)).unwrap();
    }
    let mut client = ReplicationClient::new();
    assert_ne!(client.session_id(), 0);
    assert_eq!(client.epoch(), LEGACY_EPOCH);
    assert_eq!(client.request_scoped().epoch, LEGACY_EPOCH);

    // Full reply over the scoped stream path.
    let request = client.request_scoped();
    let request_wire = request_bytes(&request, ScopedRequestKind::Snapshot);
    assert_eq!(&request_wire[..5], &SCOPED_SNAPSHOT_REQUEST_HEADER);
    let mut duplex = MemoryDuplex::new(request_wire);
    server.serve_scoped_update(&mut duplex).unwrap();
    let reply_wire = duplex.written;
    assert_eq!(&reply_wire[..5], &SCOPED_SNAPSHOT_REPLY_HEADER);
    let reply = ScopedSnapshotReply::read_frame(&mut reply_wire.as_slice(), MAX_BYTES).unwrap();
    assert_eq!(reply.session_id, client.session_id());
    assert_eq!(reply.epoch, 1);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client.accept_scoped(reply).unwrap();
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(4)));

    // Delta and up-to-date in the same epoch.
    server.publish(snapshot(5)).unwrap();
    let reply = ScopedSnapshotReply::read_frame(
        &mut snapshot_reply_bytes(&server, &client.request_scoped()).as_slice(),
        MAX_BYTES,
    )
    .unwrap();
    assert_eq!(update_kind(&reply.update), UpdateKind::Delta);
    client.accept_scoped(reply).unwrap();
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));

    let reply = ScopedSnapshotReply::read_frame(
        &mut snapshot_reply_bytes(&server, &client.request_scoped()).as_slice(),
        MAX_BYTES,
    )
    .unwrap();
    assert_eq!(update_kind(&reply.update), UpdateKind::UpToDate);
    client.accept_scoped(reply).unwrap();
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));

    // A reply claiming a new epoch with a non-full update is rejected by the
    // client even though the server is expected to force full on mismatch.
    let illegal_epoch = ScopedSnapshotReply {
        session_id: client.session_id(),
        epoch: 2,
        update: SnapshotUpdate::UpToDate,
    };
    let error = client.accept_scoped(illegal_epoch).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("epoch change requires a full snapshot"),
        "{error}"
    );
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));

    // Wrong session id in a reply is rejected without state/epoch movement.
    let valid = server.reply_scoped(&client.request_scoped()).unwrap();
    let wrong_session = ScopedSnapshotReply {
        session_id: client.session_id().wrapping_add(1),
        epoch: 1,
        update: valid,
    };
    let error = client.accept_scoped(wrong_session).unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));

    // Server-side bound session validation rejects wrong/zero sessions.
    let wrong = ScopedRequest {
        session_id: client.session_id().wrapping_add(1),
        epoch: 1,
        baseline: SnapshotBaseline::Full,
    };
    let error = server
        .reply_scoped_for_session(client.session_id(), &wrong)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    let zero_session = ScopedRequest {
        session_id: 0,
        epoch: 1,
        baseline: SnapshotBaseline::Full,
    };
    let error = server.reply_scoped(&zero_session).unwrap_err();
    assert!(
        error.to_string().contains("invalid replication session"),
        "{error}"
    );
    let expected = ScopedRequest {
        session_id: client.session_id(),
        epoch: 1,
        baseline: SnapshotBaseline::Full,
    };
    server
        .reply_scoped_for_session(client.session_id(), &expected)
        .unwrap();
    let mut duplex = MemoryDuplex::new(request_bytes(&wrong, ScopedRequestKind::Snapshot));
    let error = server
        .serve_scoped_update_for_session(client.session_id(), &mut duplex)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert!(
        duplex.written.is_empty(),
        "rejected request must not write a reply"
    );

    // A future client epoch is rejected by an older server; an unknown epoch
    // and an older epoch both force a full snapshot.
    let future = ScopedRequest {
        session_id: client.session_id(),
        epoch: 2,
        baseline: SnapshotBaseline::Confirmed {
            tick: 5,
            state_crc32c: snapshot(5).state_crc32c,
        },
    };
    let error = server.reply_scoped(&future).unwrap_err();
    assert!(error.to_string().contains("stale server epoch"), "{error}");

    // Server epoch 2 resets ticks lower: epoch change forces a full snapshot
    // and the client accepts the lower tick because it is validated under the
    // new epoch.
    let mut server2 = ReplicationServer::with_epoch(4, MAX_BYTES, 2);
    server2.publish(snapshot(1)).unwrap();
    server2.publish(snapshot(2)).unwrap();
    let epoch_request = client.request_scoped();
    let reply = ScopedSnapshotReply::read_frame(
        &mut snapshot_reply_bytes(&server2, &epoch_request).as_slice(),
        MAX_BYTES,
    )
    .unwrap();
    assert_eq!(reply.epoch, 2);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client.accept_scoped(reply).unwrap();
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(2)));

    server2.publish(snapshot(3)).unwrap();
    let reply = ScopedSnapshotReply::read_frame(
        &mut snapshot_reply_bytes(&server2, &client.request_scoped()).as_slice(),
        MAX_BYTES,
    )
    .unwrap();
    assert_eq!(update_kind(&reply.update), UpdateKind::Delta);
    client.accept_scoped(reply).unwrap();
    assert_eq!(client.confirmed().cloned(), Some(snapshot(3)));

    // Residual regression: an old epoch (1) reply with a much higher tick
    // arriving after the client switched to epoch 2 must be rejected.
    let mut old_server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    old_server.publish(snapshot(100)).unwrap();
    let old_request = ScopedRequest {
        session_id: client.session_id(),
        epoch: 1,
        baseline: SnapshotBaseline::Full,
    };
    let old_frame = snapshot_reply_bytes(&old_server, &old_request);
    let error = client
        .accept_scoped_frame(&mut old_frame.as_slice(), MAX_BYTES)
        .unwrap_err();
    assert!(error.to_string().contains("stale server epoch"), "{error}");
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(3)));

    // Reconnect: new session id, epoch knowledge preserved, old-session reply
    // rejected, fresh full reply accepted under the current epoch.
    let old_session = client.session_id();
    client.reset();
    assert_ne!(client.session_id(), old_session);
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed(), None);
    let old_session_request = ScopedRequest {
        session_id: old_session,
        epoch: 2,
        baseline: SnapshotBaseline::Confirmed {
            tick: 3,
            state_crc32c: snapshot(3).state_crc32c,
        },
    };
    let stale_session_frame = snapshot_reply_bytes(&server2, &old_session_request);
    let error = client
        .accept_scoped_frame(&mut stale_session_frame.as_slice(), MAX_BYTES)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert_eq!(client.confirmed(), None);
    let reply = ScopedSnapshotReply::read_frame(
        &mut snapshot_reply_bytes(&server2, &client.request_scoped()).as_slice(),
        MAX_BYTES,
    )
    .unwrap();
    assert_eq!(reply.session_id, client.session_id());
    assert_eq!(reply.epoch, 2);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client.accept_scoped(reply).unwrap();
    assert_eq!(client.confirmed().cloned(), Some(snapshot(3)));

    // Another epoch change with a lower tick on reconnect.
    let mut server3 = ReplicationServer::with_epoch(4, MAX_BYTES, 3);
    server3.publish(snapshot(1)).unwrap();
    let reply = ScopedSnapshotReply::read_frame(
        &mut snapshot_reply_bytes(&server3, &client.request_scoped()).as_slice(),
        MAX_BYTES,
    )
    .unwrap();
    assert_eq!(reply.epoch, 3);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client.accept_scoped(reply).unwrap();
    assert_eq!(client.epoch(), 3);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(1)));

    // Legacy v1 path remains byte-compatible and independent of scoped frames.
    let mut legacy_server = ReplicationServer::with_epoch(4, MAX_BYTES, 42);
    legacy_server.publish(snapshot(7)).unwrap();
    let mut legacy_request = Vec::new();
    SnapshotBaseline::Full
        .write_request(&mut legacy_request)
        .unwrap();
    assert_eq!(&legacy_request[..5], b"VXSB\x01");
    let mut legacy_duplex = MemoryDuplex::new(legacy_request);
    legacy_server.serve_update(&mut legacy_duplex).unwrap();
    let legacy_update_bytes = legacy_duplex.written;
    let legacy_update =
        SnapshotUpdate::read_frame(&mut legacy_update_bytes.as_slice(), MAX_BYTES).unwrap();
    let mut legacy_client = ReplicationClient::new();
    legacy_client.accept(legacy_update).unwrap();
    assert_eq!(legacy_client.confirmed().cloned(), Some(snapshot(7)));
    assert_eq!(legacy_client.epoch(), LEGACY_EPOCH);
    // Scoped reader rejects legacy frames; legacy server rejects scoped frames.
    assert!(
        ScopedSnapshotReply::read_frame(&mut legacy_update_bytes.as_slice(), MAX_BYTES).is_err()
    );
    let scoped_request_bytes = request_bytes(&client.request_scoped(), ScopedRequestKind::Snapshot);
    let mut scoped_duplex = MemoryDuplex::new(scoped_request_bytes);
    assert!(legacy_server.serve_update(&mut scoped_duplex).is_err());
    assert!(scoped_duplex.written.is_empty());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one frame-level matrix covers unkeyed scoped prediction full/delta/up-to-date, session/epoch rejection, epoch-change ack reset, stale higher-tick residual and reconnect"
)]
fn unkeyed_scoped_prediction_epoch_session_contract() {
    let registry = ComponentRegistry::default();
    let mut client = PredictionClient::new();
    assert_ne!(client.session_id(), 0);
    assert_eq!(client.epoch(), LEGACY_EPOCH);
    let mut server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    server.publish(snapshot(10)).unwrap();

    let reply = ScopedPredictionReply::read_frame(
        &mut prediction_reply_bytes(&server, &client.request_scoped(), (1, 10)).as_slice(),
        MAX_BYTES,
    )
    .unwrap();
    assert_eq!(reply.session_id, client.session_id());
    assert_eq!(reply.epoch, 1);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client
        .accept_scoped_frame(
            &mut prediction_reply_bytes(&server, &client.request_scoped(), (1, 10)).as_slice(),
            MAX_BYTES,
            &registry,
            8,
        )
        .unwrap()
        .expect("initial full installs a scene");
    assert_eq!(client.epoch(), 1);
    assert_eq!(
        client.confirmed_state(),
        Some((10, snapshot(10).state_crc32c))
    );
    assert_eq!(client.applied_input(), (1, 10));

    server.publish(snapshot(11)).unwrap();
    let delta_bytes = prediction_reply_bytes(&server, &client.request_scoped(), (2, 11));
    let reply = ScopedPredictionReply::read_frame(&mut delta_bytes.as_slice(), MAX_BYTES).unwrap();
    assert_eq!(update_kind(&reply.update), UpdateKind::Delta);
    client
        .accept_scoped_frame(&mut delta_bytes.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap();
    assert_eq!(
        client.confirmed_state(),
        Some((11, snapshot(11).state_crc32c))
    );
    assert_eq!(client.applied_input(), (2, 11));

    let up_to_date = prediction_reply_bytes(&server, &client.request_scoped(), (2, 11));
    let reply = ScopedPredictionReply::read_frame(&mut up_to_date.as_slice(), MAX_BYTES).unwrap();
    assert_eq!(update_kind(&reply.update), UpdateKind::UpToDate);
    client
        .accept_scoped_frame(&mut up_to_date.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap();
    assert_eq!(
        client.confirmed_state(),
        Some((11, snapshot(11).state_crc32c))
    );
    assert_eq!(client.applied_input(), (2, 11));

    // A new-epoch non-full prediction reply is rejected before state reset.
    let illegal_epoch = ScopedPredictionReply {
        session_id: client.session_id(),
        epoch: 2,
        applied_sequence: 2,
        applied_tick: 11,
        state_tick: 11,
        update: SnapshotUpdate::UpToDate,
    };
    let mut illegal_epoch_bytes = Vec::new();
    illegal_epoch
        .write_frame(&mut illegal_epoch_bytes, MAX_BYTES)
        .unwrap();
    let error = client
        .accept_scoped_frame(&mut illegal_epoch_bytes.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("epoch change requires a full snapshot"),
        "{error}"
    );
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.applied_input(), (2, 11));
    assert_eq!(
        client.confirmed_state(),
        Some((11, snapshot(11).state_crc32c))
    );

    // Wrong session reply is rejected without changing state or epoch.
    let mut wrong_request = client.request_scoped();
    wrong_request.session_id = client.session_id().wrapping_add(1);
    let wrong_session = prediction_reply_bytes(&server, &wrong_request, (2, 11));
    let error = client
        .accept_scoped_frame(&mut wrong_session.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.applied_input(), (2, 11));
    assert_eq!(
        client.confirmed_state(),
        Some((11, snapshot(11).state_crc32c))
    );

    // Server-side bound session validation rejects a wrong session.
    let bound_wrong = ScopedRequest {
        session_id: client.session_id().wrapping_add(1),
        epoch: 1,
        baseline: client.baseline(),
    };
    let error = server
        .prediction_reply_scoped_for_session(client.session_id(), &bound_wrong, (2, 11))
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    // A future client epoch is rejected by the prediction reply path too.
    let future = ScopedRequest {
        session_id: client.session_id(),
        epoch: 2,
        baseline: SnapshotBaseline::Full,
    };
    let error = server
        .prediction_reply_scoped(&future, (2, 11))
        .unwrap_err();
    assert!(error.to_string().contains("stale server epoch"), "{error}");

    // Epoch change: new server epoch resets ticks and acknowledgement; only a
    // full snapshot is allowed and the client resets applied ack accordingly.
    let mut server2 = ReplicationServer::with_epoch(4, MAX_BYTES, 2);
    server2.publish(snapshot(1)).unwrap();
    server2.publish(snapshot(2)).unwrap();
    let req = client.request_scoped();
    let reply = ScopedPredictionReply::read_frame(
        &mut prediction_reply_bytes(&server2, &req, (1, 2)).as_slice(),
        MAX_BYTES,
    )
    .unwrap();
    assert_eq!(reply.epoch, 2);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client
        .accept_scoped_frame(
            &mut prediction_reply_bytes(&server2, &req, (1, 2)).as_slice(),
            MAX_BYTES,
            &registry,
            8,
        )
        .unwrap();
    assert_eq!(client.epoch(), 2);
    assert_eq!(
        client.confirmed_state(),
        Some((2, snapshot(2).state_crc32c))
    );
    assert_eq!(client.applied_input(), (1, 2));

    // Old epoch (1) frame with a higher tick and higher ack is rejected as a
    // stale server epoch without changing epoch/state/ack.
    let mut old_server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    old_server.publish(snapshot(100)).unwrap();
    let old_request = ScopedRequest {
        session_id: client.session_id(),
        epoch: 1,
        baseline: SnapshotBaseline::Full,
    };
    let old_frame = prediction_reply_bytes(&old_server, &old_request, (9, 100));
    let error = client
        .accept_scoped_frame(&mut old_frame.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(error.to_string().contains("stale server epoch"), "{error}");
    assert_eq!(client.epoch(), 2);
    assert_eq!(
        client.confirmed_state(),
        Some((2, snapshot(2).state_crc32c))
    );
    assert_eq!(client.applied_input(), (1, 2));

    // Reconnect/new session: reset assigns a new session id, preserves the
    // accepted epoch and applies the current epoch's full reply.
    let old_session = client.session_id();
    client.reset();
    assert_ne!(client.session_id(), old_session);
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed_state(), None);
    server2.publish(snapshot(3)).unwrap();
    let stale_session_request = ScopedRequest {
        session_id: old_session,
        epoch: 2,
        baseline: SnapshotBaseline::Full,
    };
    let stale_session_bytes = prediction_reply_bytes(&server2, &stale_session_request, (2, 3));
    let error = client
        .accept_scoped_frame(&mut stale_session_bytes.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert_eq!(client.confirmed_state(), None);
    let fresh_request = client.request_scoped();
    let fresh_bytes = prediction_reply_bytes(&server2, &fresh_request, (2, 3));
    client
        .accept_scoped_frame(&mut fresh_bytes.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap()
        .expect("fresh full installs a scene");
    assert_eq!(client.epoch(), 2);
    assert_eq!(
        client.confirmed_state(),
        Some((3, snapshot(3).state_crc32c))
    );
    assert_eq!(client.applied_input(), (2, 3));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one frame-level matrix covers keyed scoped snapshot and prediction authentication, session/epoch/tag tamper, wrong-key/session, replay, stale ack, epoch-change reset, stale higher-tick regression, persistent watermark and reconnect"
)]
fn keyed_scoped_snapshot_and_prediction_epoch_contract() {
    let key = key_from_seed(0x81);
    let other = key_from_seed(0x82);

    // --- Keyed scoped snapshot ------------------------------------------------
    let mut server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    for tick in 1..=4 {
        server.publish(snapshot(tick)).unwrap();
    }
    let mut client = ReplicationClient::new();
    let request = client.request_scoped();
    let bytes = keyed_snapshot_reply_bytes(&server, &request, 100, &key);
    assert_eq!(&bytes[..5], &SCOPED_AUTHENTICATED_SNAPSHOT_HEADER);
    let reply =
        ScopedAuthenticatedSnapshotReply::read_frame(&mut bytes.as_slice(), MAX_BYTES).unwrap();
    assert_eq!(reply.session_id, client.session_id());
    assert_eq!(reply.epoch, 1);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client.accept_authenticated_scoped(reply, &key).unwrap();
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.last_nonce(), Some(100));
    assert_eq!(client.confirmed().cloned(), Some(snapshot(4)));

    // Fresh delta frame used for tamper/wrong-key/wrong-session rejection.
    server.publish(snapshot(5)).unwrap();
    let request = client.request_scoped();
    let valid = keyed_snapshot_reply_bytes(&server, &request, 101, &key);
    for offset in [SESSION_OFFSET, EPOCH_OFFSET, SCOPED_SNAPSHOT_TAG_OFFSET] {
        let mut tampered = valid.clone();
        flip(&mut tampered, offset);
        let error = client
            .accept_authenticated_scoped_frame(&mut tampered.as_slice(), &key, MAX_BYTES)
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "keyed snapshot tamper at {offset} must fail auth: {error}"
        );
        assert_eq!(client.last_nonce(), Some(100));
        assert_eq!(client.epoch(), 1);
        assert_eq!(client.confirmed().cloned(), Some(snapshot(4)));
    }
    let wrong_key = keyed_snapshot_reply_bytes(&server, &request, 102, &other);
    let error = client
        .accept_authenticated_scoped_frame(&mut wrong_key.as_slice(), &key, MAX_BYTES)
        .unwrap_err();
    assert!(error.to_string().contains("authentication"), "{error}");
    let mut wrong_request = request;
    wrong_request.session_id = client.session_id().wrapping_add(1);
    let signed_wrong_session = keyed_snapshot_reply_bytes(&server, &wrong_request, 103, &key);
    let error = client
        .accept_authenticated_scoped_frame(&mut signed_wrong_session.as_slice(), &key, MAX_BYTES)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert_eq!(client.last_nonce(), Some(100));
    assert_eq!(client.confirmed().cloned(), Some(snapshot(4)));

    // Valid delta, then replay of the same signed record.
    client
        .accept_authenticated_scoped_frame(&mut valid.as_slice(), &key, MAX_BYTES)
        .unwrap();
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.last_nonce(), Some(101));
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));
    let error = client
        .accept_authenticated_scoped_frame(&mut valid.as_slice(), &key, MAX_BYTES)
        .unwrap_err();
    assert!(error.to_string().contains("replay"), "{error}");
    assert_eq!(client.last_nonce(), Some(101));
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));

    let up_to_date = keyed_snapshot_reply_bytes(&server, &client.request_scoped(), 104, &key);
    let reply = ScopedAuthenticatedSnapshotReply::read_frame(&mut up_to_date.as_slice(), MAX_BYTES)
        .unwrap();
    assert_eq!(update_kind(&reply.update), UpdateKind::UpToDate);
    client.accept_authenticated_scoped(reply, &key).unwrap();
    assert_eq!(client.last_nonce(), Some(104));

    // Epoch change: keyed full snapshot under epoch 2 with a lower tick.
    let mut server2 = ReplicationServer::with_epoch(4, MAX_BYTES, 2);
    server2.publish(snapshot(1)).unwrap();
    server2.publish(snapshot(2)).unwrap();
    let epoch_request = client.request_scoped();
    let epoch_bytes = keyed_snapshot_reply_bytes(&server2, &epoch_request, 105, &key);
    let reply =
        ScopedAuthenticatedSnapshotReply::read_frame(&mut epoch_bytes.as_slice(), MAX_BYTES)
            .unwrap();
    assert_eq!(reply.epoch, 2);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client.accept_authenticated_scoped(reply, &key).unwrap();
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.last_nonce(), Some(105));
    assert_eq!(client.confirmed().cloned(), Some(snapshot(2)));

    // Keyed reconnect: fresh session id, retained epoch, fresh full snapshot
    // accepted above the previous nonce.
    let previous_session = client.session_id();
    client.reset();
    assert_ne!(client.session_id(), previous_session);
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed(), None);
    let reconnect_request = client.request_scoped();
    let reconnect_bytes = keyed_snapshot_reply_bytes(&server2, &reconnect_request, 107, &key);
    let reply =
        ScopedAuthenticatedSnapshotReply::read_frame(&mut reconnect_bytes.as_slice(), MAX_BYTES)
            .unwrap();
    assert_eq!(reply.session_id, client.session_id());
    assert_eq!(reply.epoch, 2);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    client.accept_authenticated_scoped(reply, &key).unwrap();
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.last_nonce(), Some(107));
    assert_eq!(client.confirmed().cloned(), Some(snapshot(2)));

    // Old epoch (1) frame with a higher tick signed correctly must be rejected
    // as a stale epoch without consuming its nonce or changing state.
    let mut old_server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    old_server.publish(snapshot(100)).unwrap();
    let old_request = ScopedRequest {
        session_id: client.session_id(),
        epoch: 1,
        baseline: SnapshotBaseline::Full,
    };
    let old_bytes = keyed_snapshot_reply_bytes(&old_server, &old_request, 106, &key);
    let error = client
        .accept_authenticated_scoped_frame(&mut old_bytes.as_slice(), &key, MAX_BYTES)
        .unwrap_err();
    assert!(error.to_string().contains("stale server epoch"), "{error}");
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.last_nonce(), Some(107));
    assert_eq!(client.confirmed().cloned(), Some(snapshot(2)));

    // Server-side bound session rejects a wrong-session keyed request.
    let bound_wrong = ScopedRequest {
        session_id: client.session_id().wrapping_add(1),
        epoch: 2,
        baseline: client.request(),
    };
    let error = server2
        .reply_authenticated_scoped_for_session(client.session_id(), &bound_wrong, 107, &key)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");

    // --- Keyed scoped prediction with persistent watermark --------------------
    let registry = ComponentRegistry::default();
    let dir = TempDir::new("keyed-prediction");
    let watermark_path = dir.path().join("client.auth.watermark");
    let mut predictor =
        AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &watermark_path)
            .unwrap();
    assert_ne!(predictor.session_id(), 0);
    assert_eq!(predictor.epoch(), LEGACY_EPOCH);
    assert_eq!(predictor.persistent_last(), None);
    let mut prediction_server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    prediction_server.publish(snapshot(10)).unwrap();

    let initial = keyed_prediction_reply_bytes(
        &prediction_server,
        &predictor.request_scoped(),
        (1, 10),
        200,
        &key,
    );
    assert_eq!(&initial[..5], &SCOPED_AUTHENTICATED_PREDICTION_HEADER);
    let reply =
        ScopedAuthenticatedPredictionReply::read_frame(&mut initial.as_slice(), MAX_BYTES).unwrap();
    assert_eq!(reply.session_id, predictor.session_id());
    assert_eq!(reply.epoch, 1);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    predictor
        .accept_scoped_prediction(reply, &registry, 8)
        .unwrap()
        .expect("initial full prediction installs a scene");
    assert_eq!(predictor.epoch(), 1);
    assert_eq!(predictor.applied_input(), (1, 10));
    assert_eq!(
        predictor.confirmed_state(),
        Some((10, snapshot(10).state_crc32c))
    );
    assert_eq!(predictor.last_nonce(), Some(200));
    assert_eq!(predictor.persistent_last(), Some(200));
    assert_persistent(&watermark_path, &key, Some(200));

    prediction_server.publish(snapshot(11)).unwrap();
    let delta = keyed_prediction_reply_bytes(
        &prediction_server,
        &predictor.request_scoped(),
        (2, 11),
        201,
        &key,
    );
    predictor
        .accept_scoped_frame(&mut delta.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap();
    assert_eq!(predictor.applied_input(), (2, 11));
    assert_eq!(
        predictor.confirmed_state(),
        Some((11, snapshot(11).state_crc32c))
    );
    assert_eq!(predictor.last_nonce(), Some(201));
    assert_eq!(predictor.persistent_last(), Some(201));

    let up_to_date = keyed_prediction_reply_bytes(
        &prediction_server,
        &predictor.request_scoped(),
        (2, 11),
        202,
        &key,
    );
    predictor
        .accept_scoped_frame(&mut up_to_date.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap();
    assert_eq!(predictor.last_nonce(), Some(202));
    assert_eq!(predictor.persistent_last(), Some(202));
    assert_persistent(&watermark_path, &key, Some(202));

    // Replaying the accepted prediction record is rejected without watermark
    // or state movement.
    let error = predictor
        .accept_scoped_frame(&mut up_to_date.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(error.to_string().contains("replay"), "{error}");
    assert_eq!(predictor.last_nonce(), Some(202));
    assert_eq!(predictor.persistent_last(), Some(202));
    assert_eq!(predictor.applied_input(), (2, 11));

    let fresh = keyed_prediction_reply_bytes(
        &prediction_server,
        &predictor.request_scoped(),
        (2, 11),
        203,
        &key,
    );
    for offset in [SESSION_OFFSET, EPOCH_OFFSET, SCOPED_PREDICTION_TAG_OFFSET] {
        let mut tampered = fresh.clone();
        flip(&mut tampered, offset);
        let error = predictor
            .accept_scoped_frame(&mut tampered.as_slice(), MAX_BYTES, &registry, 8)
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "keyed prediction tamper at {offset} must fail auth: {error}"
        );
        assert_eq!(predictor.last_nonce(), Some(202));
        assert_eq!(predictor.persistent_last(), Some(202));
        assert_eq!(predictor.epoch(), 1);
        assert_eq!(predictor.applied_input(), (2, 11));
        assert_eq!(
            predictor.confirmed_state(),
            Some((11, snapshot(11).state_crc32c))
        );
    }
    let wrong_key = keyed_prediction_reply_bytes(
        &prediction_server,
        &predictor.request_scoped(),
        (2, 11),
        204,
        &other,
    );
    let error = predictor
        .accept_scoped_frame(&mut wrong_key.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(error.to_string().contains("authentication"), "{error}");
    assert_eq!(predictor.persistent_last(), Some(202));

    let mut wrong_request = predictor.request_scoped();
    wrong_request.session_id = predictor.session_id().wrapping_add(1);
    let signed_wrong_session =
        keyed_prediction_reply_bytes(&prediction_server, &wrong_request, (2, 11), 205, &key);
    let error = predictor
        .accept_scoped_frame(
            &mut signed_wrong_session.as_slice(),
            MAX_BYTES,
            &registry,
            8,
        )
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert_eq!(predictor.last_nonce(), Some(202));
    assert_eq!(predictor.persistent_last(), Some(202));
    assert_eq!(predictor.applied_input(), (2, 11));

    // Freshly signed reply with an old acknowledgement is rejected before
    // state/watermark movement.
    let stale_ack = keyed_prediction_reply_bytes(
        &prediction_server,
        &predictor.request_scoped(),
        (1, 10),
        206,
        &key,
    );
    let error = predictor
        .accept_scoped_frame(&mut stale_ack.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(
        error.to_string().contains("stale prediction reply"),
        "{error}"
    );
    assert_eq!(predictor.last_nonce(), Some(202));
    assert_eq!(predictor.persistent_last(), Some(202));
    assert_eq!(predictor.applied_input(), (2, 11));

    // Epoch change resets tick and applied acknowledgement for prediction.
    let mut prediction_server2 = ReplicationServer::with_epoch(4, MAX_BYTES, 2);
    prediction_server2.publish(snapshot(1)).unwrap();
    prediction_server2.publish(snapshot(2)).unwrap();
    let epoch_request = predictor.request_scoped();
    let epoch_bytes =
        keyed_prediction_reply_bytes(&prediction_server2, &epoch_request, (1, 2), 207, &key);
    let reply =
        ScopedAuthenticatedPredictionReply::read_frame(&mut epoch_bytes.as_slice(), MAX_BYTES)
            .unwrap();
    assert_eq!(reply.epoch, 2);
    assert_eq!(update_kind(&reply.update), UpdateKind::Full);
    predictor
        .accept_scoped_prediction(reply, &registry, 8)
        .unwrap()
        .expect("epoch-change full installs a scene");
    assert_eq!(predictor.epoch(), 2);
    assert_eq!(predictor.applied_input(), (1, 2));
    assert_eq!(
        predictor.confirmed_state(),
        Some((2, snapshot(2).state_crc32c))
    );
    assert_eq!(predictor.last_nonce(), Some(207));
    assert_eq!(predictor.persistent_last(), Some(207));
    assert_persistent(&watermark_path, &key, Some(207));

    // Old epoch higher-tick prediction frame rejected as stale epoch; nonce
    // and persistent high-water remain untouched.
    let mut old_prediction_server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    old_prediction_server.publish(snapshot(100)).unwrap();
    let old_request = ScopedRequest {
        session_id: predictor.session_id(),
        epoch: 1,
        baseline: SnapshotBaseline::Full,
    };
    let old_prediction =
        keyed_prediction_reply_bytes(&old_prediction_server, &old_request, (9, 100), 208, &key);
    let error = predictor
        .accept_scoped_frame(&mut old_prediction.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(error.to_string().contains("stale server epoch"), "{error}");
    assert_eq!(predictor.epoch(), 2);
    assert_eq!(predictor.last_nonce(), Some(207));
    assert_eq!(predictor.persistent_last(), Some(207));
    assert_eq!(predictor.applied_input(), (1, 2));
    assert_eq!(
        predictor.confirmed_state(),
        Some((2, snapshot(2).state_crc32c))
    );

    // Reconnect/new process: reload persistent watermark, learn the epoch via
    // a forced full reply, then continue with `synchronize_scoped_authenticated`.
    let mut reconnected =
        AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &watermark_path)
            .unwrap();
    assert_ne!(reconnected.session_id(), predictor.session_id());
    assert_eq!(reconnected.epoch(), LEGACY_EPOCH);
    assert_eq!(reconnected.persistent_last(), Some(207));
    prediction_server2.publish(snapshot(3)).unwrap();
    let reconnect_bytes = keyed_prediction_reply_bytes(
        &prediction_server2,
        &reconnected.request_scoped(),
        (2, 3),
        209,
        &key,
    );
    assert_eq!(
        update_kind(
            &ScopedAuthenticatedPredictionReply::read_frame(
                &mut reconnect_bytes.as_slice(),
                MAX_BYTES
            )
            .unwrap()
            .update
        ),
        UpdateKind::Full
    );
    reconnected
        .accept_scoped_frame(&mut reconnect_bytes.as_slice(), MAX_BYTES, &registry, 8)
        .unwrap()
        .expect("reconnect full installs a scene");
    assert_eq!(reconnected.epoch(), 2);
    assert_eq!(reconnected.applied_input(), (2, 3));
    assert_eq!(
        reconnected.confirmed_state(),
        Some((3, snapshot(3).state_crc32c))
    );
    assert_eq!(reconnected.last_nonce(), Some(209));
    assert_eq!(reconnected.persistent_last(), Some(209));

    prediction_server2.publish(snapshot(4)).unwrap();
    let sync_request = reconnected.request_scoped();
    let sync_reply =
        keyed_prediction_reply_bytes(&prediction_server2, &sync_request, (3, 4), 210, &key);
    let mut duplex = MemoryDuplex::new(sync_reply);
    let scene = reconnected
        .synchronize_scoped_authenticated(&mut duplex, &registry, 8, MAX_BYTES)
        .unwrap()
        .expect("scoped authenticated synchronize installs delta scene");
    assert!(
        scene
            .resolve(&voxy_scene::ObjectId("player".into()))
            .is_some()
    );
    assert_eq!(
        duplex.written,
        request_bytes(&sync_request, ScopedRequestKind::Prediction)
    );
    assert_eq!(reconnected.applied_input(), (3, 4));
    assert_eq!(
        reconnected.confirmed_state(),
        Some((4, snapshot(4).state_crc32c))
    );
    assert_eq!(reconnected.last_nonce(), Some(210));
    assert_eq!(reconnected.persistent_last(), Some(210));
    assert_persistent(&watermark_path, &key, Some(210));

    // Reset starts a new connection/session while preserving the accepted
    // epoch, applied acknowledgement and replay high-waters.
    let previous_session = reconnected.session_id();
    reconnected.reset();
    assert_ne!(reconnected.session_id(), previous_session);
    assert_eq!(reconnected.epoch(), 2);
    assert_eq!(reconnected.confirmed_state(), None);
    assert_eq!(reconnected.applied_input(), (3, 4));
    assert_eq!(reconnected.last_nonce(), Some(210));
    assert_eq!(reconnected.persistent_last(), Some(210));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one scenario covers durable epoch loading, stale rejection, higher-epoch persistence and anchor-loss fail-closed behavior"
)]
fn authenticated_prediction_client_persists_anchored_epoch_and_fails_closed() {
    let key = key_from_seed(0x83);
    let registry = ComponentRegistry::default();
    let dir = TempDir::new("prediction-epoch");
    let watermark_path = dir.path().join("auth.watermark");
    let epoch_path = dir.path().join("auth.epoch");
    let mut predictor = AuthenticatedPredictionClient::with_persistent_session(
        key.clone(),
        &watermark_path,
        &epoch_path,
    )
    .unwrap();
    assert_eq!(predictor.epoch(), LEGACY_EPOCH);

    let mut server = ReplicationServer::with_epoch(4, MAX_BYTES, 3);
    server.publish(snapshot(2)).unwrap();
    let bytes =
        keyed_prediction_reply_bytes(&server, &predictor.request_scoped(), (1, 2), 300, &key);
    let reply =
        ScopedAuthenticatedPredictionReply::read_frame(&mut bytes.as_slice(), MAX_BYTES).unwrap();
    predictor
        .accept_scoped_prediction(reply, &registry, 8)
        .unwrap();
    assert_eq!(predictor.epoch(), 3);
    assert_eq!(
        PersistentClientEpoch::load(&epoch_path, Some(&key))
            .unwrap()
            .epoch(),
        3
    );
    assert!(state_anchor_path(&epoch_path).exists());

    // A reloaded client seeds its epoch baseline from durable state and
    // rejects a correctly signed lower-epoch frame without consuming nonce or
    // changing state.
    let mut reloaded = AuthenticatedPredictionClient::with_persistent_session(
        key.clone(),
        &watermark_path,
        &epoch_path,
    )
    .unwrap();
    assert_eq!(reloaded.epoch(), 3);
    let mut stale_server = ReplicationServer::with_epoch(4, MAX_BYTES, 2);
    stale_server.publish(snapshot(50)).unwrap();
    let mut stale_request = reloaded.request_scoped();
    stale_request.epoch = 2;
    let stale = keyed_prediction_reply_bytes(&stale_server, &stale_request, (1, 1), 301, &key);
    let reply =
        ScopedAuthenticatedPredictionReply::read_frame(&mut stale.as_slice(), MAX_BYTES).unwrap();
    let error = reloaded
        .accept_scoped_prediction(reply, &registry, 8)
        .unwrap_err();
    assert!(error.to_string().contains("stale server epoch"), "{error}");
    assert_eq!(reloaded.epoch(), 3);
    assert_eq!(reloaded.last_nonce(), Some(300));
    assert_eq!(reloaded.persistent_last(), Some(300));
    assert_eq!(reloaded.confirmed_state(), None);

    // A higher epoch is accepted and persisted with its anchor companion.
    let mut higher_server = ReplicationServer::with_epoch(4, MAX_BYTES, 4);
    higher_server.publish(snapshot(1)).unwrap();
    let higher = keyed_prediction_reply_bytes(
        &higher_server,
        &reloaded.request_scoped(),
        (1, 1),
        302,
        &key,
    );
    let reply =
        ScopedAuthenticatedPredictionReply::read_frame(&mut higher.as_slice(), MAX_BYTES).unwrap();
    reloaded
        .accept_scoped_prediction(reply, &registry, 8)
        .unwrap();
    assert_eq!(reloaded.epoch(), 4);
    assert_eq!(
        PersistentClientEpoch::load(&epoch_path, Some(&key))
            .unwrap()
            .epoch(),
        4
    );
    let anchor = std::fs::read(state_anchor_path(&epoch_path)).unwrap();
    let watermark_bytes = std::fs::read(&watermark_path).unwrap();

    // Losing the epoch companion after a valid state fails closed before the
    // staged client, nonce watermark or replay watermark are committed.
    std::fs::remove_file(state_anchor_path(&epoch_path)).unwrap();
    let mut next_server = ReplicationServer::with_epoch(4, MAX_BYTES, 5);
    next_server.publish(snapshot(1)).unwrap();
    let next =
        keyed_prediction_reply_bytes(&next_server, &reloaded.request_scoped(), (2, 1), 303, &key);
    let reply =
        ScopedAuthenticatedPredictionReply::read_frame(&mut next.as_slice(), MAX_BYTES).unwrap();
    let error = reloaded
        .accept_scoped_prediction(reply, &registry, 8)
        .unwrap_err();
    assert!(
        error.to_string().contains("anchor") || error.to_string().contains("epoch"),
        "{error}"
    );
    assert_eq!(reloaded.epoch(), 4);
    assert_eq!(reloaded.last_nonce(), Some(302));
    assert_eq!(
        reloaded.confirmed_state(),
        Some((1, snapshot(1).state_crc32c))
    );
    assert_eq!(std::fs::read(&watermark_path).unwrap(), watermark_bytes);
    // Restore the exact anchored pair for clean inspection/cleanup.
    std::fs::write(state_anchor_path(&epoch_path), anchor).unwrap();
    assert_eq!(
        PersistentClientEpoch::load(&epoch_path, Some(&key))
            .unwrap()
            .epoch(),
        4
    );
}

// ---------------------------------------------------------------------------
// Real loopback TCP scoped epoch/session qualification
// ---------------------------------------------------------------------------

struct ScopedTcpServer {
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl ScopedTcpServer {
    fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind scoped TCP server");
        listener
            .set_nonblocking(true)
            .expect("nonblocking scoped listener");
        let addr = listener.local_addr().expect("scoped TCP address");
        let shutdown = Arc::new(AtomicBool::new(false));
        let thread_shutdown = Arc::clone(&shutdown);
        let handle = thread::Builder::new()
            .name("voxy-epoch-tcp-server".into())
            .spawn(move || scoped_tcp_server_loop(listener, thread_shutdown))
            .expect("spawn scoped TCP server");
        Self {
            addr,
            shutdown,
            handle: Some(handle),
        }
    }

    fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = TcpStream::connect(self.addr);
            handle.join().expect("scoped TCP server thread joined");
        }
    }
}

impl Drop for ScopedTcpServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn write_scoped_tcp_reply(
    stream: &mut TcpStream,
    server: &ReplicationServer,
    request: &ScopedRequest,
) {
    let update = server.reply_scoped(request).expect("server scoped reply");
    let reply = ScopedSnapshotReply {
        session_id: request.session_id,
        epoch: server.epoch(),
        update,
    };
    reply
        .write_frame(stream, MAX_BYTES)
        .expect("write scoped TCP reply");
}

fn scoped_tcp_server_loop(listener: TcpListener, shutdown: Arc<AtomicBool>) {
    let mut server = ReplicationServer::with_epoch(4, MAX_BYTES, 1);
    for tick in 1..=4 {
        server.publish(snapshot(tick)).unwrap();
    }
    let mut step = 0_u64;
    while !shutdown.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                if shutdown.load(Ordering::Acquire) {
                    break;
                }
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_nodelay(true);
                let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
                let _ = stream.set_write_timeout(Some(READ_TIMEOUT));
                let mut header = [0u8; 5];
                if stream.read_exact(&mut header).is_err() {
                    continue;
                }
                let parsed = if header == SCOPED_SNAPSHOT_REQUEST_HEADER {
                    ScopedRequest::read_body(ScopedRequestKind::Snapshot, &mut stream)
                } else if header == SCOPED_PREDICTION_REQUEST_HEADER {
                    ScopedRequest::read_body(ScopedRequestKind::Prediction, &mut stream)
                } else {
                    continue;
                };
                let Ok(request) = parsed else {
                    continue;
                };
                match step {
                    0 => write_scoped_tcp_reply(&mut stream, &server, &request),
                    1 => {
                        server.publish(snapshot(5)).unwrap();
                        write_scoped_tcp_reply(&mut stream, &server, &request);
                    }
                    2 => write_scoped_tcp_reply(&mut stream, &server, &request),
                    3 => {
                        // Simulate a dropped connection/reply; client must retry.
                        let _ = stream;
                        step += 1;
                        continue;
                    }
                    4 => write_scoped_tcp_reply(&mut stream, &server, &request),
                    5 => {
                        // Server restart with a new epoch and lower ticks.
                        server = ReplicationServer::with_epoch(4, MAX_BYTES, 2);
                        server.publish(snapshot(1)).unwrap();
                        server.publish(snapshot(2)).unwrap();
                        write_scoped_tcp_reply(&mut stream, &server, &request);
                    }
                    6 => {
                        // Residual repro over TCP: an old-epoch frame with a much
                        // higher tick arrives while the client is on epoch 2.
                        let stale = ScopedSnapshotReply {
                            session_id: request.session_id,
                            epoch: 1,
                            update: SnapshotUpdate::Full(std::borrow::Cow::Owned(snapshot(100))),
                        };
                        stale
                            .write_frame(&mut stream, MAX_BYTES)
                            .expect("write stale epoch frame");
                    }
                    7 => {
                        server.publish(snapshot(3)).unwrap();
                        write_scoped_tcp_reply(&mut stream, &server, &request);
                    }
                    8 => {
                        server.publish(snapshot(4)).unwrap();
                        write_scoped_tcp_reply(&mut stream, &server, &request);
                    }
                    _ => write_scoped_tcp_reply(&mut stream, &server, &request),
                }
                step += 1;
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

fn scoped_tcp_round(addr: SocketAddr, client: &mut ReplicationClient) -> Result<(), String> {
    let mut stream = TcpStream::connect(addr).map_err(|error| format!("connect: {error}"))?;
    stream
        .set_read_timeout(Some(READ_TIMEOUT))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(READ_TIMEOUT))
        .map_err(|error| error.to_string())?;
    client
        .request_scoped()
        .write_snapshot_request(&mut stream)
        .map_err(|error| format!("write request: {error}"))?;
    stream
        .flush()
        .map_err(|error| format!("flush request: {error}"))?;
    let reply = ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES)
        .map_err(|error| format!("read reply: {error}"))?;
    client
        .accept_scoped(reply)
        .map_err(|error| format!("accept reply: {error}"))
}

#[test]
fn scoped_epoch_session_full_delta_retry_reconnect_over_real_tcp() {
    let started = std::time::Instant::now();
    let mut tcp = ScopedTcpServer::start();
    let mut client = ReplicationClient::new();
    let initial_session = client.session_id();

    // Full and delta/up-to-date exchanges over real loopback TCP.
    scoped_tcp_round(tcp.addr, &mut client).expect("initial scoped full over TCP");
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(4)));
    scoped_tcp_round(tcp.addr, &mut client).expect("scoped delta over TCP");
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));
    scoped_tcp_round(tcp.addr, &mut client).expect("scoped up-to-date over TCP");
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));

    // Dropped reply: client retries the same session/epoch request.
    let dropped = scoped_tcp_round(tcp.addr, &mut client);
    assert!(dropped.is_err(), "dropped reply must surface as an error");
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));
    scoped_tcp_round(tcp.addr, &mut client).expect("retry after drop over TCP");
    assert_eq!(client.epoch(), 1);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(5)));

    // Epoch change forces a full reply under epoch 2 with a lower tick.
    scoped_tcp_round(tcp.addr, &mut client).expect("epoch change full over TCP");
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(2)));

    // Old epoch (1) frame with tick 100 arrives over TCP: rejected as stale.
    let stale = scoped_tcp_round(tcp.addr, &mut client).unwrap_err();
    assert!(
        stale.contains("stale server epoch"),
        "unexpected stale epoch error: {stale}"
    );
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(2)));

    scoped_tcp_round(tcp.addr, &mut client).expect("recovery delta after stale epoch");
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(3)));

    // Reconnect: new session id, epoch retained, fresh full accepted.
    client.reset();
    assert_ne!(client.session_id(), initial_session);
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed(), None);
    scoped_tcp_round(tcp.addr, &mut client).expect("reconnect full over TCP");
    assert_eq!(client.epoch(), 2);
    assert_eq!(client.confirmed().cloned(), Some(snapshot(4)));
    assert_eq!(client.session_id(), client.session_id());

    tcp.shutdown();
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "real TCP epoch test exceeded bound: {:?}",
        started.elapsed()
    );
}

#[test]
fn scoped_defaults_session_ids_and_wire_bounds() {
    let a = ReplicationServer::new(2, MAX_BYTES);
    let b = ReplicationServer::new(2, MAX_BYTES);
    assert_ne!(a.epoch(), LEGACY_EPOCH);
    assert_ne!(b.epoch(), LEGACY_EPOCH);
    assert_ne!(
        a.epoch(),
        b.epoch(),
        "new server instances use distinct epochs"
    );
    let mut changed = ReplicationServer::with_epoch(2, MAX_BYTES, 9);
    assert_eq!(changed.epoch(), 9);
    assert!(changed.set_epoch(LEGACY_EPOCH).is_err());
    changed.set_epoch(10).unwrap();
    assert_eq!(changed.epoch(), 10);

    let c1 = ReplicationClient::new();
    let c2 = ReplicationClient::new();
    assert_ne!(c1.session_id(), 0);
    assert_ne!(c2.session_id(), 0);
    assert_ne!(c1.session_id(), c2.session_id());
    assert!(ReplicationClient::with_session(0).is_err());
    assert_eq!(
        ReplicationClient::with_session(55).unwrap().session_id(),
        55
    );
    assert!(PredictionClient::with_session(0).is_err());
    assert_ne!(
        PredictionClient::new().session_id(),
        PredictionClient::new().session_id()
    );
    assert_ne!(
        AuthenticatedPredictionClient::new(key_from_seed(0x90)).session_id(),
        AuthenticatedPredictionClient::new(key_from_seed(0x90)).session_id()
    );

    // Truncated, oversized and wrong-header scoped frames are rejected.
    let mut server = ReplicationServer::with_epoch(2, MAX_BYTES, 1);
    server.publish(snapshot(1)).unwrap();
    let request = ScopedRequest::new(7, LEGACY_EPOCH, SnapshotBaseline::Full).unwrap();
    let valid = snapshot_reply_bytes(&server, &request);
    let mut truncated = &valid[..valid.len() - 1];
    assert!(ScopedSnapshotReply::read_frame(&mut truncated, MAX_BYTES).is_err());
    let mut reader = valid.as_slice();
    assert!(ScopedSnapshotReply::read_frame(&mut reader, valid.len() - 1).is_err());
    let mut wrong_header = valid.clone();
    wrong_header[0] = b'X';
    assert!(ScopedSnapshotReply::read_frame(&mut wrong_header.as_slice(), MAX_BYTES).is_err());
    let short = [0u8; 3];
    assert!(ScopedRequest::read_entry(&mut short.as_slice()).is_err());
    let prediction_wire = request_bytes(&request, ScopedRequestKind::Prediction);
    assert!(ScopedSnapshotReply::read_frame(&mut prediction_wire.as_slice(), MAX_BYTES).is_err());
    let mut duplex = MemoryDuplex::new(prediction_wire);
    assert!(server.serve_scoped_update(&mut duplex).is_err());
    assert!(duplex.written.is_empty());
}
