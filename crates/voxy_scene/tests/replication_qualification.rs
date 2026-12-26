//! ENG-12 deterministic replication qualification under controlled network faults.
//!
//! Every scenario is driven by fixed seeds and logical steps: no wall clock,
//! threads or OS sockets are involved. A bounded [`FaultLink`] injects
//! latency jitter, packet loss, duplication, reordering (newer packets may
//! overtake older pending packets) and bounded-queue drops.
//!
//! # Fault matrix
//!
//! | Scenario | Downlink / uplink faults | Recovery assertions |
//! | --- | --- | --- |
//! | [`faulty_session_converges_full_delta_uptodate`] | latency 1-4, 18% loss, 25% duplication, reorder lane, queue cap 4 | Full + Delta + UpToDate observed, final state == server, accepted ticks monotonic, bounded retries/steps, no panics |
//! | [`stale_baseline_after_history_eviction_full_resync`] | lossy uplink/downlink after tick 1 confirmation | evicted baseline forces Full resync, no stale delta, final state == server |
//! | [`out_of_order_old_frames_and_duplicates_do_not_corrupt_state`] | scripted bounded reorder queue (latency 1..8) | old full/delta and UpToDate without baseline rejected, duplicate authoritative full idempotent, divergent same-tick full rejected, state unchanged |
//! | [`reconnect_mid_delta_reconciles_without_stale_baseline`] | scripted delayed old delta/full across reconnect | mid-delta reconnect/Full resync, delayed old delta rejected before/after resync, divergent old-epoch same-tick full rejected |
//! | [`bounded_queues_drop_and_recover_with_bounded_retries`] | latency 2-5, 12% loss, 20% duplication, queue cap 2 | bounded queue depth <= capacity, full-queue drops observed, retries bounded, final state == server |
//! | [`seeded_snapshot_session_is_reproducible`] | repeated fixed-seed run | identical state, accepted trace, retry count and fault statistics |
//! | [`keyed_snapshot_and_prediction_frames_survive_faults`] | keyed loss/duplication/reordering + replay/tamper injection | `AuthenticatedPredictionClient` applies signed prediction/ack frames; nonce monotonic across retries/block rollover, stale ack/replay/wrong-key/tamper rejected, persistent watermark advances only on accepted replies |
//! | [`persistent_keyed_watermark_survives_reconnect`] | scripted reorder queue across a fresh client session | reloaded persistent watermark rejects old snapshot replay, accepts fresh snapshot + prediction frames and advances across the new session |
//! | [`keyed_character_and_checkpoint_records_share_watermark`] | character/checkpoint records through loss/dup/reorder + invalid signed frames | family prefix/domain validation, watermark/NonceWatermark advance only after accepted records, replay rejected, persistent watermark survives new session |
//! | [`prediction_client_reconciles_ack_and_state_under_faults`] | synchronous `PredictionClient::synchronize` through seeded loss/reorder/duplication/timeouts | ack and state monotonic, stale ack/old replies rejected, final scene/ack match server, bounded attempts |
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use voxy_scene::{
    AUTHENTICATED_CHARACTER_HEADER, AUTHENTICATED_CHECKPOINT_HEADER, AUTHENTICATED_HEADER,
    AUTHENTICATED_PREDICTION_HEADER, AuthenticatedPredictionClient, AuthenticatedRecordKind,
    AuthenticatedReply, ComponentRegistry, NonceWatermark, ObjectId, PersistentWatermark,
    PredictionClient, PredictionUpdate, ReplicationClient, ReplicationKey, ReplicationServer,
    SERVER_NONCE_BYTES, SceneDeltaStreamError, SceneDocument, SceneObject, SceneSnapshotDelta,
    ServerNonceCounter, SnapshotBaseline, SnapshotUpdate, TickSnapshot, authenticated_prefix_u64,
    owned_full, read_authenticated_record, write_authenticated_record,
};

const MAX_BYTES: usize = 64 * 1024;
const QUALIFICATION_SEED: u64 = 0x51A7_2026_0A11_0001;

// ---------------------------------------------------------------------------
// Deterministic PRNG and fault-injecting bounded link
// ---------------------------------------------------------------------------

/// SplitMix64: small, fully deterministic PRNG with no platform dependence.
#[derive(Clone, Debug)]
struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    fn chance(&mut self, permille: u16) -> bool {
        permille > 0 && self.next_u64() % 1000 < u64::from(permille)
    }

    fn range_inclusive(&mut self, minimum: u64, maximum: u64) -> u64 {
        assert!(
            minimum <= maximum,
            "invalid deterministic latency range {minimum}..={maximum}"
        );
        minimum + self.next_u64() % (maximum - minimum + 1)
    }
}

/// Seedable fault profile for one direction of a simulated link.
#[derive(Clone, Copy, Debug)]
struct FaultProfile {
    seed: u64,
    latency_min: u64,
    latency_max: u64,
    loss_permille: u16,
    duplicate_permille: u16,
    reorder_permille: u16,
    capacity: usize,
}

impl FaultProfile {
    const fn lossy(seed: u64) -> Self {
        Self {
            seed,
            latency_min: 1,
            latency_max: 4,
            loss_permille: 180,
            duplicate_permille: 250,
            reorder_permille: 250,
            capacity: 4,
        }
    }

    const fn congested(seed: u64) -> Self {
        Self {
            seed,
            latency_min: 2,
            latency_max: 5,
            loss_permille: 120,
            duplicate_permille: 200,
            reorder_permille: 200,
            capacity: 2,
        }
    }

    const fn scripted(seed: u64, capacity: usize) -> Self {
        Self {
            seed,
            latency_min: 0,
            latency_max: 0,
            loss_permille: 0,
            duplicate_permille: 0,
            reorder_permille: 0,
            capacity,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct LinkStats {
    sent: usize,
    lost: usize,
    dropped_full: usize,
    duplicated: usize,
    reordered: usize,
    delivered: usize,
    max_depth: usize,
    pending: usize,
}

#[derive(Clone, Debug)]
struct Packet {
    id: u64,
    payload: Vec<u8>,
    deliver_at: u64,
}

struct FaultLink {
    profile: FaultProfile,
    rng: Rng,
    queue: Vec<Packet>,
    next_id: u64,
    sent: usize,
    lost: usize,
    dropped_full: usize,
    duplicated: usize,
    reordered: usize,
    delivered: usize,
    max_depth: usize,
}

impl FaultLink {
    fn new(profile: FaultProfile) -> Self {
        assert!(profile.capacity > 0, "bounded queue needs capacity");
        assert!(
            profile.latency_min <= profile.latency_max,
            "latency range must be ordered"
        );
        Self {
            profile,
            rng: Rng::new(profile.seed),
            queue: Vec::new(),
            next_id: 0,
            sent: 0,
            lost: 0,
            dropped_full: 0,
            duplicated: 0,
            reordered: 0,
            delivered: 0,
            max_depth: 0,
        }
    }

    /// Enqueues a packet using the seeded fault profile.
    fn send(&mut self, payload: Vec<u8>, now: u64) {
        self.sent += 1;
        if self.rng.chance(self.profile.loss_permille) {
            self.lost += 1;
            return;
        }
        let duplicate = self.rng.chance(self.profile.duplicate_permille);
        if duplicate {
            self.duplicated += 1;
        }
        let base_latency = if self.rng.chance(self.profile.reorder_permille) {
            self.profile.latency_min
        } else {
            self.rng
                .range_inclusive(self.profile.latency_min, self.profile.latency_max)
        };
        self.push(payload.clone(), now, base_latency);
        if duplicate {
            let extra = self.rng.range_inclusive(1, self.profile.latency_max.max(1));
            self.push(payload, now, base_latency.saturating_add(extra));
        }
    }

    /// Enqueues a packet with an explicit latency (used by scripted reorder cases).
    fn send_with_latency(&mut self, payload: Vec<u8>, now: u64, latency: u64) {
        self.sent += 1;
        self.push(payload, now, latency);
    }

    fn push(&mut self, payload: Vec<u8>, now: u64, latency: u64) {
        if self.queue.len() >= self.profile.capacity {
            self.dropped_full += 1;
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let deliver_at = now.saturating_add(latency);
        // A new packet overtakes an older pending packet if it will be delivered
        // first. Count actual reorderings rather than merely sampled jitter.
        if self
            .queue
            .iter()
            .any(|pending| pending.id < id && pending.deliver_at > deliver_at)
        {
            self.reordered += 1;
        }
        let packet = Packet {
            id,
            payload,
            deliver_at,
        };
        let index = self
            .queue
            .partition_point(|pending| (pending.deliver_at, pending.id) <= (deliver_at, id));
        self.queue.insert(index, packet);
        self.max_depth = self.max_depth.max(self.queue.len());
    }

    fn pop_ready(&mut self, now: u64) -> Option<Packet> {
        if self
            .queue
            .first()
            .is_some_and(|packet| packet.deliver_at <= now)
        {
            let packet = self.queue.remove(0);
            self.delivered += 1;
            Some(packet)
        } else {
            None
        }
    }

    fn pending(&self) -> usize {
        self.queue.len()
    }

    fn stats(&self) -> LinkStats {
        LinkStats {
            sent: self.sent,
            lost: self.lost,
            dropped_full: self.dropped_full,
            duplicated: self.duplicated,
            reordered: self.reordered,
            delivered: self.delivered,
            max_depth: self.max_depth,
            pending: self.pending(),
        }
    }
}

struct FaultNetwork {
    c2s: FaultLink,
    s2c: FaultLink,
    now: u64,
}

impl FaultNetwork {
    fn new(c2s: FaultProfile, s2c: FaultProfile) -> Self {
        Self {
            c2s: FaultLink::new(c2s),
            s2c: FaultLink::new(s2c),
            now: 0,
        }
    }

    fn send_request(&mut self, payload: Vec<u8>) {
        self.c2s.send(payload, self.now);
    }

    fn send_reply(&mut self, payload: Vec<u8>) {
        self.s2c.send(payload, self.now);
    }

    fn send_reply_with_latency(&mut self, payload: Vec<u8>, latency: u64) {
        self.s2c.send_with_latency(payload, self.now, latency);
    }

    fn pop_request(&mut self) -> Option<Packet> {
        self.c2s.pop_ready(self.now)
    }

    fn pop_reply(&mut self) -> Option<Packet> {
        self.s2c.pop_ready(self.now)
    }

    fn advance(&mut self) {
        self.now += 1;
    }

    fn stats(&self) -> (LinkStats, LinkStats) {
        (self.c2s.stats(), self.s2c.stats())
    }
}

// ---------------------------------------------------------------------------
// Deterministic scene snapshots and temporary directories
// ---------------------------------------------------------------------------

fn scene_document(epoch: u64, tick: u64) -> SceneDocument {
    let x = tick as f32 * 0.25 + epoch as f32 * 100.0;
    let mut objects = vec![
        SceneObject {
            id: ObjectId("anchor".into()),
            parent: None,
            name: format!("anchor-e{epoch}"),
            active: true,
            translation: [0.0, 0.0, 0.0],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: BTreeMap::new(),
        },
        SceneObject {
            id: ObjectId("player".into()),
            parent: None,
            name: "Player".into(),
            active: true,
            translation: [x, 1.0, (tick % 5) as f32],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: BTreeMap::new(),
        },
    ];
    if tick.is_multiple_of(2) {
        objects.push(SceneObject {
            id: ObjectId("crate".into()),
            parent: None,
            name: format!("crate-{epoch}-{tick}"),
            active: true,
            translation: [tick as f32, 0.5, x],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: BTreeMap::new(),
        });
    }
    if tick.is_multiple_of(3) {
        objects.push(SceneObject {
            id: ObjectId("beacon".into()),
            parent: None,
            name: "Beacon".into(),
            active: tick.is_multiple_of(2),
            translation: [x, 2.0, tick as f32],
            precise_translation_bits: None,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            components: BTreeMap::new(),
        });
    }
    SceneDocument {
        version: 1,
        objects,
    }
}

fn scene_snapshot(epoch: u64, tick: u64) -> TickSnapshot {
    TickSnapshot::from_document(tick, scene_document(epoch, tick))
        .expect("valid deterministic scene")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "voxy-replication-qualification-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("create qualification temp dir");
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

// ---------------------------------------------------------------------------
// Server and client simulation
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SnapshotKind {
    Full,
    Delta,
    UpToDate,
}

fn update_kind(update: &SnapshotUpdate<'_>) -> SnapshotKind {
    match update {
        SnapshotUpdate::Full(_) => SnapshotKind::Full,
        SnapshotUpdate::Delta(_) => SnapshotKind::Delta,
        SnapshotUpdate::UpToDate => SnapshotKind::UpToDate,
    }
}

fn update_tick(update: &SnapshotUpdate<'_>, latest_tick: u64) -> u64 {
    match update {
        SnapshotUpdate::Full(snapshot) => snapshot.tick,
        SnapshotUpdate::Delta(delta) => delta.target_tick,
        SnapshotUpdate::UpToDate => latest_tick,
    }
}

#[derive(Debug)]
struct ServerFrame {
    bytes: Vec<u8>,
    kind: SnapshotKind,
    state_tick: u64,
    nonce: Option<u64>,
}

struct SimServer {
    replication: ReplicationServer,
    latest: Option<TickSnapshot>,
    published_ticks: Vec<u64>,
    max_bytes: usize,
    key: Option<ReplicationKey>,
    nonce_counter: Option<ServerNonceCounter>,
    generated_nonces: Vec<u64>,
    applied: (u64, u64),
}

impl SimServer {
    fn new(
        max_history: usize,
        max_bytes: usize,
        key: Option<ReplicationKey>,
        nonce_counter: Option<ServerNonceCounter>,
    ) -> Self {
        assert_eq!(
            key.is_some(),
            nonce_counter.is_some(),
            "keyed server needs a nonce counter"
        );
        Self {
            replication: ReplicationServer::new(max_history, max_bytes),
            latest: None,
            published_ticks: Vec::new(),
            max_bytes,
            key,
            nonce_counter,
            generated_nonces: Vec::new(),
            applied: (0, 0),
        }
    }

    fn publish(&mut self, snapshot: TickSnapshot) {
        self.replication
            .publish(snapshot.clone())
            .expect("server publish valid snapshot");
        self.published_ticks.push(snapshot.tick);
        self.latest = Some(snapshot);
    }

    fn latest(&self) -> &TickSnapshot {
        self.latest.as_ref().expect("server published a snapshot")
    }

    fn set_applied(&mut self, sequence: u64, tick: u64) {
        assert_eq!(
            sequence == 0,
            tick == 0,
            "applied ack sequence and tick must zero together"
        );
        assert!(
            self.latest
                .as_ref()
                .is_none_or(|latest| tick <= latest.tick),
            "applied ack tick cannot exceed authoritative state"
        );
        self.applied = (sequence, tick);
    }

    fn next_nonce(&mut self) -> u64 {
        let nonce = self
            .nonce_counter
            .as_mut()
            .expect("keyed server nonce counter")
            .next_nonce()
            .expect("server nonce counter available");
        self.generated_nonces.push(nonce);
        nonce
    }

    fn snapshot_reply(&mut self, request: &[u8]) -> ServerFrame {
        let mut reader = request;
        let baseline = SnapshotBaseline::read_request(&mut reader).expect("snapshot request");
        assert!(
            reader.is_empty(),
            "snapshot request must not have trailing bytes"
        );
        let latest_tick = self.latest().tick;
        let key = self.key.clone();
        if let Some(key) = key {
            let nonce = self.next_nonce();
            let reply = self
                .replication
                .reply_authenticated(baseline, nonce, &key)
                .expect("authenticated snapshot reply");
            let kind = update_kind(&reply.update);
            let state_tick = update_tick(&reply.update, latest_tick);
            let mut bytes = Vec::new();
            reply
                .write_frame(&mut bytes, self.max_bytes)
                .expect("write signed snapshot frame");
            ServerFrame {
                bytes,
                kind,
                state_tick,
                nonce: Some(nonce),
            }
        } else {
            let update = self
                .replication
                .reply(baseline)
                .expect("plain snapshot reply");
            let kind = update_kind(&update);
            let state_tick = update_tick(&update, latest_tick);
            let mut bytes = Vec::new();
            update
                .write_frame(&mut bytes, self.max_bytes)
                .expect("write snapshot frame");
            ServerFrame {
                bytes,
                kind,
                state_tick,
                nonce: None,
            }
        }
    }

    fn prediction_reply(&mut self, request: &[u8]) -> ServerFrame {
        let mut reader = request;
        let mut header = [0; 5];
        reader
            .read_exact(&mut header)
            .expect("prediction request header");
        assert_eq!(header, PredictionUpdate::HEADER);
        let baseline = SnapshotBaseline::read_request(&mut reader).expect("prediction baseline");
        assert!(
            reader.is_empty(),
            "prediction request must not have trailing bytes"
        );
        let update = self
            .replication
            .reply(baseline)
            .expect("prediction snapshot reply");
        let kind = update_kind(&update);
        let state_tick = update_tick(&update, self.latest().tick);
        let applied = self.applied;
        assert!(
            applied.1 <= state_tick,
            "applied ack tick {} exceeds state tick {state_tick}",
            applied.1
        );
        let prediction = PredictionUpdate {
            applied_sequence: applied.0,
            applied_tick: applied.1,
            state_tick,
            update,
        };
        let key = self.key.clone();
        let mut bytes = Vec::new();
        let nonce = if let Some(key) = key {
            let nonce = self.next_nonce();
            prediction
                .write_authenticated_frame(&mut bytes, nonce, &key, self.max_bytes)
                .expect("write signed prediction frame");
            Some(nonce)
        } else {
            prediction
                .write_frame(&mut bytes, self.max_bytes)
                .expect("write prediction frame");
            None
        };
        ServerFrame {
            bytes,
            kind,
            state_tick,
            nonce,
        }
    }

    fn signed_record(
        &mut self,
        kind: AuthenticatedRecordKind,
        prefix: &[u8],
        payload: &[u8],
    ) -> (Vec<u8>, u64) {
        let key = self.key.clone().expect("keyed server");
        let nonce = self.next_nonce();
        let mut bytes = Vec::new();
        write_authenticated_record(
            &mut bytes,
            kind,
            prefix,
            nonce,
            payload,
            &key,
            self.max_bytes,
        )
        .expect("write signed record");
        (bytes, nonce)
    }
}

#[derive(Default)]
struct SnapshotClient {
    client: ReplicationClient,
    key: Option<ReplicationKey>,
    persistent: Option<PersistentWatermark>,
    accepted_ticks: Vec<u64>,
    accepted_nonces: Vec<u64>,
    accepted_kinds: Vec<SnapshotKind>,
    rejected: Vec<String>,
    last_up_to_date_tick: Option<u64>,
}

impl SnapshotClient {
    fn plain() -> Self {
        Self::default()
    }

    fn keyed(path: &Path, key: ReplicationKey) -> Self {
        let persistent = PersistentWatermark::load(path, &key).expect("load client watermark");
        Self {
            client: ReplicationClient::new(),
            key: Some(key),
            persistent: Some(persistent),
            ..Self::default()
        }
    }

    fn request(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.client
            .request()
            .write_request(&mut bytes)
            .expect("encode snapshot baseline");
        bytes
    }

    fn reconnect(&mut self) {
        self.client.reset();
    }

    fn confirmed(&self) -> Option<&TickSnapshot> {
        self.client.confirmed()
    }

    fn persistent_last(&self) -> Option<u64> {
        self.persistent.as_ref().and_then(PersistentWatermark::last)
    }

    fn reject(&mut self, message: String) -> String {
        self.rejected.push(message.clone());
        message
    }

    fn handle_snapshot(&mut self, bytes: &[u8]) -> Result<SnapshotKind, String> {
        if let Some(key) = self.key.clone() {
            let mut reader = bytes;
            let reply = AuthenticatedReply::read_frame(&mut reader, MAX_BYTES)
                .map_err(|error| self.reject(format!("decode signed snapshot: {error}")))?;
            let kind = update_kind(&reply.update);
            let nonce = reply.nonce;
            if let Some(persistent) = &self.persistent
                && persistent.last().is_some_and(|last| nonce <= last)
            {
                return Err(self.reject(format!("persistent replay rejected nonce {nonce}")));
            }
            if let Err(error) = self.client.accept_authenticated(reply, &key) {
                return Err(self.reject(format!("auth snapshot accept: {error}")));
            }
            if let Some(persistent) = &mut self.persistent
                && let Err(error) = persistent.accept(nonce)
            {
                return Err(self.reject(format!("persistent watermark update: {error}")));
            }
            let tick = self.client.confirmed().expect("confirmed").tick;
            self.accepted_ticks.push(tick);
            self.accepted_nonces.push(nonce);
            self.accepted_kinds.push(kind);
            if kind == SnapshotKind::UpToDate {
                self.last_up_to_date_tick = Some(tick);
            }
            Ok(kind)
        } else {
            let mut reader = bytes;
            let update = SnapshotUpdate::read_frame(&mut reader, MAX_BYTES)
                .map_err(|error| self.reject(format!("decode snapshot: {error}")))?;
            let kind = update_kind(&update);
            if let Err(error) = self.client.accept(update) {
                return Err(self.reject(format!("snapshot accept: {error}")));
            }
            let tick = self.client.confirmed().expect("confirmed").tick;
            self.accepted_ticks.push(tick);
            self.accepted_kinds.push(kind);
            if kind == SnapshotKind::UpToDate {
                self.last_up_to_date_tick = Some(tick);
            }
            Ok(kind)
        }
    }
}

// ---------------------------------------------------------------------------
// Snapshot session driver and fault-matrix regressions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct SnapshotSessionConfig {
    c2s: FaultProfile,
    s2c: FaultProfile,
    final_tick: u64,
    max_history: usize,
    publish_every: u64,
    retry_after: u64,
    max_retries: usize,
    max_steps: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SnapshotSessionSummary {
    final_tick: u64,
    final_crc: u32,
    client_tick: u64,
    client_crc: u32,
    final_objects: usize,
    client_objects: usize,
    accepted_ticks: Vec<u64>,
    accepted_kinds: Vec<SnapshotKind>,
    rejected: usize,
    retries: usize,
    steps: u64,
    up_to_date_seen: bool,
    c2s: LinkStats,
    s2c: LinkStats,
}

fn lossy_snapshot_config(seed: u64) -> SnapshotSessionConfig {
    SnapshotSessionConfig {
        c2s: FaultProfile::lossy(seed),
        s2c: FaultProfile::lossy(seed ^ 0xA5A5_5A5A_1234_5678),
        final_tick: 8,
        max_history: 8,
        publish_every: 4,
        retry_after: 2,
        max_retries: 80,
        max_steps: 500,
    }
}

fn run_faulty_snapshot_session(config: &SnapshotSessionConfig) -> SnapshotSessionSummary {
    assert!(config.final_tick >= 1);
    assert!(config.publish_every > 0);
    let mut server = SimServer::new(config.max_history, MAX_BYTES, None, None);
    server.publish(scene_snapshot(0, 1));
    let mut client = SnapshotClient::plain();
    let mut network = FaultNetwork::new(config.c2s, config.s2c);
    let mut next_tick = 2_u64;
    let mut retries = 0_usize;
    let mut last_request_at = 0_u64;
    network.send_request(client.request());

    let mut steps = 0_u64;
    loop {
        while next_tick <= config.final_tick
            && network.now >= (next_tick - 1).saturating_mul(config.publish_every)
        {
            server.publish(scene_snapshot(0, next_tick));
            next_tick += 1;
        }
        while let Some(packet) = network.pop_request() {
            let frame = server.snapshot_reply(&packet.payload);
            network.send_reply(frame.bytes);
        }
        while let Some(packet) = network.pop_reply() {
            let _ = client.handle_snapshot(&packet.payload);
        }

        let all_published = next_tick > config.final_tick;
        let confirmed_latest = client.confirmed() == Some(server.latest());
        let up_to_date = client.last_up_to_date_tick == Some(config.final_tick);
        let drained = network.c2s.pending() == 0 && network.s2c.pending() == 0;
        if all_published && confirmed_latest && up_to_date && drained {
            break;
        }
        assert!(
            steps < config.max_steps,
            "snapshot session did not converge in {} steps: client={:?}, server={:?}, up_to_date={:?}, links=({}, {}), retries={}, rejected={:?}",
            config.max_steps,
            client.confirmed().map(|s| (s.tick, s.state_crc32c)),
            Some((server.latest().tick, server.latest().state_crc32c)),
            client.last_up_to_date_tick,
            network.c2s.pending(),
            network.s2c.pending(),
            retries,
            client.rejected
        );

        let settled = all_published && confirmed_latest && up_to_date;
        if !settled
            && network.now >= last_request_at + config.retry_after
            && retries < config.max_retries
        {
            network.send_request(client.request());
            retries += 1;
            last_request_at = network.now;
        }
        network.advance();
        steps += 1;
    }

    let server_latest = server.latest();
    let client_confirmed = client.confirmed().expect("client converged");
    assert_eq!(client_confirmed, server_latest);
    assert!(
        client
            .accepted_ticks
            .windows(2)
            .all(|pair| pair[0] <= pair[1])
    );
    let (c2s, s2c) = network.stats();
    SnapshotSessionSummary {
        final_tick: server_latest.tick,
        final_crc: server_latest.state_crc32c,
        client_tick: client_confirmed.tick,
        client_crc: client_confirmed.state_crc32c,
        final_objects: server_latest.document.objects.len(),
        client_objects: client_confirmed.document.objects.len(),
        accepted_ticks: client.accepted_ticks,
        accepted_kinds: client.accepted_kinds,
        rejected: client.rejected.len(),
        retries,
        steps,
        up_to_date_seen: client.last_up_to_date_tick == Some(config.final_tick),
        c2s,
        s2c,
    }
}

fn drain_valid_records(
    network: &mut FaultNetwork,
    client: &mut RecordClient,
    watermark_path: &Path,
    key: &ReplicationKey,
    expected_persistent: &mut Option<u64>,
    accepted_character: &mut usize,
    accepted_checkpoint: &mut usize,
) {
    while let Some(packet) = network.pop_reply() {
        let kind = record_kind_for_frame(&packet.payload);
        match client.handle(kind, &packet.payload) {
            Ok(receipt) => {
                assert!(
                    expected_persistent.is_none_or(|last| receipt.nonce > last),
                    "accepted nonce must strictly increase"
                );
                *expected_persistent = Some(receipt.nonce);
                match receipt.kind {
                    AuthenticatedRecordKind::Character => *accepted_character += 1,
                    AuthenticatedRecordKind::Checkpoint => *accepted_checkpoint += 1,
                    _ => unreachable!(),
                }
                assert_eq!(client.watermark.last(), *expected_persistent);
                assert_eq!(client.persistent.last(), *expected_persistent);
                assert_eq!(persistent_last(watermark_path, key), *expected_persistent);
            }
            Err(error) => {
                assert_eq!(
                    persistent_last(watermark_path, key),
                    *expected_persistent,
                    "rejected record {error} must not advance the persistent watermark"
                );
                assert_eq!(client.watermark.last(), *expected_persistent);
                assert_eq!(client.persistent.last(), *expected_persistent);
            }
        }
    }
}

#[test]
fn faulty_session_converges_full_delta_uptodate() {
    let config = lossy_snapshot_config(QUALIFICATION_SEED);
    let summary = run_faulty_snapshot_session(&config);
    assert_eq!(summary.client_tick, summary.final_tick);
    assert_eq!(summary.client_crc, summary.final_crc);
    assert_eq!(summary.client_objects, summary.final_objects);
    assert!(summary.up_to_date_seen);
    assert!(summary.retries < config.max_retries);
    assert!(summary.steps < config.max_steps);
    assert!(
        summary.c2s.lost > 0 || summary.s2c.lost > 0,
        "fixed seed must exercise packet loss: {summary:?}"
    );
    assert!(
        summary.c2s.duplicated > 0 || summary.s2c.duplicated > 0,
        "fixed seed must exercise duplication: {summary:?}"
    );
    assert!(
        summary.c2s.reordered > 0 || summary.s2c.reordered > 0,
        "fixed seed must exercise reordering: {summary:?}"
    );
    assert!(summary.c2s.max_depth <= config.c2s.capacity);
    assert!(summary.s2c.max_depth <= config.s2c.capacity);
    assert!(summary.c2s.pending == 0 && summary.s2c.pending == 0);
    assert!(summary.accepted_kinds.contains(&SnapshotKind::Full));
    assert!(summary.accepted_kinds.contains(&SnapshotKind::Delta));
    assert!(summary.accepted_kinds.contains(&SnapshotKind::UpToDate));
    assert!(
        summary
            .accepted_ticks
            .windows(2)
            .all(|pair| pair[0] <= pair[1]),
        "accepted ticks must never regress: {:?}",
        summary.accepted_ticks
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one scenario confirms tick 1 under faults, evicts the baseline and verifies full resync to tick 7"
)]
fn stale_baseline_after_history_eviction_full_resync() {
    let c2s = FaultProfile::lossy(QUALIFICATION_SEED ^ 0x0101);
    let s2c = FaultProfile::lossy(QUALIFICATION_SEED ^ 0x0202);
    let mut server = SimServer::new(3, MAX_BYTES, None, None);
    server.publish(scene_snapshot(0, 1));
    let mut client = SnapshotClient::plain();
    let mut network = FaultNetwork::new(c2s, s2c);
    let mut retries = 0_usize;
    let mut last_request = 0_u64;
    network.send_request(client.request());

    let mut steps = 0_u64;
    let mut phase_a_kinds = Vec::new();
    loop {
        while let Some(packet) = network.pop_request() {
            let frame = server.snapshot_reply(&packet.payload);
            phase_a_kinds.push(frame.kind);
            network.send_reply(frame.bytes);
        }
        while let Some(packet) = network.pop_reply() {
            let _ = client.handle_snapshot(&packet.payload);
        }
        let confirmed = client.confirmed().map(|snapshot| snapshot.tick) == Some(1);
        let drained = network.c2s.pending() == 0 && network.s2c.pending() == 0;
        if confirmed && drained {
            break;
        }
        assert!(steps < 300, "phase A did not confirm tick 1");
        if !confirmed && network.now >= last_request + 2 && retries < 80 {
            network.send_request(client.request());
            retries += 1;
            last_request = network.now;
        }
        network.advance();
        steps += 1;
    }
    assert!(
        phase_a_kinds.iter().all(|kind| *kind == SnapshotKind::Full),
        "fresh baseline should always receive full: {phase_a_kinds:?}"
    );

    for tick in 2..=7 {
        server.publish(scene_snapshot(0, tick));
    }
    assert_eq!(server.replication.history_len(), 3);
    let baseline_bytes = client.request();
    let baseline = SnapshotBaseline::read_request(&mut baseline_bytes.as_slice())
        .expect("decode confirmed baseline");
    assert_eq!(
        baseline,
        SnapshotBaseline::Confirmed {
            tick: 1,
            state_crc32c: scene_snapshot(0, 1).state_crc32c,
        }
    );

    let mut phase_b_kinds = Vec::new();
    let mut phase_b_retries = 0_usize;
    network.send_request(client.request());
    last_request = network.now;
    let mut steps_b = 0_u64;
    loop {
        while let Some(packet) = network.pop_request() {
            let frame = server.snapshot_reply(&packet.payload);
            phase_b_kinds.push(frame.kind);
            network.send_reply(frame.bytes);
        }
        while let Some(packet) = network.pop_reply() {
            let _ = client.handle_snapshot(&packet.payload);
        }
        let confirmed = client.confirmed().map(|snapshot| snapshot.tick) == Some(7);
        let drained = network.c2s.pending() == 0 && network.s2c.pending() == 0;
        if confirmed && drained {
            break;
        }
        assert!(steps_b < 400, "phase B did not resync to tick 7");
        if !confirmed && network.now >= last_request + 2 && phase_b_retries < 120 {
            network.send_request(client.request());
            phase_b_retries += 1;
            last_request = network.now;
        }
        network.advance();
        steps_b += 1;
    }
    assert!(
        phase_b_kinds.iter().all(|kind| *kind == SnapshotKind::Full),
        "evicted baseline must force full resync, never a stale delta: {phase_b_kinds:?}"
    );
    assert!(
        phase_b_retries > 0,
        "lossy link should have retried the resync request"
    );
    assert_eq!(client.confirmed(), Some(server.latest()));
    assert_eq!(client.confirmed().unwrap().tick, 7);
    assert_eq!(
        client.confirmed().unwrap().state_crc32c,
        scene_snapshot(0, 7).state_crc32c
    );
    assert!(
        client
            .accepted_ticks
            .windows(2)
            .all(|pair| pair[0] <= pair[1])
    );
    assert_eq!(network.c2s.pending(), 0);
    assert_eq!(network.s2c.pending(), 0);
}

fn plain_update_frame(update: SnapshotUpdate<'_>) -> Vec<u8> {
    let mut bytes = Vec::new();
    update
        .write_frame(&mut bytes, MAX_BYTES)
        .expect("encode plain update frame");
    bytes
}

fn plain_full_frame(snapshot: &TickSnapshot) -> Vec<u8> {
    plain_update_frame(SnapshotUpdate::Full(Cow::Borrowed(snapshot)))
}

#[test]
fn out_of_order_old_frames_and_duplicates_do_not_corrupt_state() {
    let authoritative = scene_snapshot(0, 4);
    let divergent = scene_snapshot(1, 4);
    assert_ne!(authoritative.state_crc32c, divergent.state_crc32c);
    let profile = FaultProfile::scripted(QUALIFICATION_SEED ^ 0x0303, 16);
    let mut network = FaultNetwork::new(profile, profile);
    let old_full_tick2 = plain_full_frame(&scene_snapshot(0, 2));
    let old_full_tick3 = plain_full_frame(&scene_snapshot(0, 3));
    let old_delta = plain_update_frame(SnapshotUpdate::Delta(SceneSnapshotDelta::diff(
        &scene_snapshot(0, 2),
        &scene_snapshot(0, 3),
    )));
    let authoritative_full = plain_full_frame(&authoritative);
    let divergent_full = plain_full_frame(&divergent);
    let up_to_date = plain_update_frame(SnapshotUpdate::UpToDate);

    // Enqueue deliberately out of delivery order. Delivery order is:
    // UpToDate(1), authoritative full(2), duplicate full(3), divergent full(5),
    // old delta(6), old full tick 3(7), old full tick 2(8).
    network.send_reply_with_latency(old_full_tick2, 8);
    network.send_reply_with_latency(up_to_date, 1);
    network.send_reply_with_latency(divergent_full, 5);
    network.send_reply_with_latency(authoritative_full.clone(), 2);
    network.send_reply_with_latency(authoritative_full, 3);
    network.send_reply_with_latency(old_delta, 6);
    network.send_reply_with_latency(old_full_tick3, 7);

    let mut client = SnapshotClient::plain();
    let mut outcomes: Vec<Result<SnapshotKind, String>> = Vec::new();
    for _ in 0..=10 {
        while let Some(packet) = network.pop_reply() {
            outcomes.push(client.handle_snapshot(&packet.payload));
        }
        network.advance();
    }
    assert_eq!(outcomes.len(), 7);
    assert!(outcomes[0].is_err(), "UpToDate before baseline must fail");
    assert!(
        outcomes[0]
            .as_ref()
            .unwrap_err()
            .contains("acknowledgement without a baseline")
    );
    assert_eq!(outcomes[1], Ok(SnapshotKind::Full));
    assert_eq!(
        outcomes[2],
        Ok(SnapshotKind::Full),
        "duplicate authoritative full is idempotent"
    );
    assert!(
        outcomes[3].is_err(),
        "divergent same-tick full must be rejected"
    );
    assert!(
        outcomes[3]
            .as_ref()
            .unwrap_err()
            .contains("authoritative state changed within a confirmed tick"),
        "unexpected divergent error: {:?}",
        outcomes[3]
    );
    assert!(
        outcomes[4].is_err(),
        "old delta after newer full must be rejected"
    );
    assert!(
        outcomes[4]
            .as_ref()
            .unwrap_err()
            .contains("delta base tick mismatch"),
        "unexpected delta error: {:?}",
        outcomes[4]
    );
    assert!(
        outcomes[5].is_err() && outcomes[6].is_err(),
        "older full snapshots must be rejected as stale"
    );
    assert!(
        outcomes[5]
            .as_ref()
            .unwrap_err()
            .contains("stale full snapshot")
    );
    assert!(
        outcomes[6]
            .as_ref()
            .unwrap_err()
            .contains("stale full snapshot")
    );
    let stats = network.s2c.stats();
    assert!(
        stats.reordered > 0,
        "scripted queue must reorder: {stats:?}"
    );
    assert!(stats.max_depth <= profile.capacity);
    assert_eq!(stats.pending, 0);
    assert_eq!(client.confirmed(), Some(&authoritative));
    assert_eq!(client.accepted_ticks, [4, 4]);
    assert_eq!(client.rejected.len(), 5);
}

#[test]
fn reconnect_mid_delta_reconciles_without_stale_baseline() {
    let profile = FaultProfile::scripted(QUALIFICATION_SEED ^ 0x0404, 16);
    let mut network = FaultNetwork::new(profile, profile);
    let mut epoch0 = SimServer::new(8, MAX_BYTES, None, None);
    epoch0.publish(scene_snapshot(0, 1));
    epoch0.publish(scene_snapshot(0, 2));
    let mut client = SnapshotClient::plain();

    // Initial connection confirms epoch0 tick 2.
    let initial = epoch0.snapshot_reply(&client.request());
    assert_eq!(initial.kind, SnapshotKind::Full);
    network.send_reply_with_latency(initial.bytes, 0);
    let first = network
        .pop_reply()
        .expect("initial full delivered at now 0");
    assert_eq!(
        client.handle_snapshot(&first.payload),
        Ok(SnapshotKind::Full)
    );
    assert_eq!(client.confirmed().unwrap().tick, 2);

    // Request a delta 2 -> 3 and lose the connection while it is in flight.
    epoch0.publish(scene_snapshot(0, 3));
    let old_delta = epoch0.snapshot_reply(&client.request());
    assert_eq!(old_delta.kind, SnapshotKind::Delta);
    assert_eq!(old_delta.state_tick, 3);
    // Reconnect: clear the client baseline and fetch a full state from a new
    // authority at the same tick (divergent content).
    client.reconnect();
    assert_eq!(client.confirmed(), None);
    let mut epoch1 = SimServer::new(8, MAX_BYTES, None, None);
    for tick in 1..=4 {
        epoch1.publish(scene_snapshot(1, tick));
    }
    let new_full = epoch1.snapshot_reply(&client.request());
    assert_eq!(new_full.kind, SnapshotKind::Full);
    assert_eq!(new_full.state_tick, 4);
    let old_full_tick2 = plain_full_frame(&scene_snapshot(0, 2));
    let old_full_tick3 = plain_full_frame(&scene_snapshot(0, 3));
    let divergent_same_tick = plain_full_frame(&scene_snapshot(0, 4));

    // Enqueue with explicit latencies: the in-flight old delta arrives after
    // reconnect but before the new full (no baseline), the new full establishes
    // epoch1 tick 4, then delayed old-epoch frames and a duplicate new full
    // arrive in reordered order.
    network.send_reply_with_latency(divergent_same_tick, 9);
    network.send_reply_with_latency(old_delta.bytes.clone(), 1);
    network.send_reply_with_latency(old_full_tick2, 8);
    network.send_reply_with_latency(new_full.bytes.clone(), 4);
    network.send_reply_with_latency(old_delta.bytes, 11);
    network.send_reply_with_latency(old_full_tick3, 10);
    network.send_reply_with_latency(new_full.bytes, 6);

    let mut outcomes = Vec::new();
    for _ in 0..=14 {
        while let Some(packet) = network.pop_reply() {
            outcomes.push(client.handle_snapshot(&packet.payload));
        }
        network.advance();
    }
    assert_eq!(outcomes.len(), 7);
    assert!(
        outcomes[0].is_err()
            && outcomes[0]
                .as_ref()
                .unwrap_err()
                .contains("without a baseline"),
        "in-flight old delta before resync must be rejected: {:?}",
        outcomes[0]
    );
    assert_eq!(outcomes[1], Ok(SnapshotKind::Full));
    assert_eq!(
        outcomes[2],
        Ok(SnapshotKind::Full),
        "duplicate new full is idempotent"
    );
    assert!(
        outcomes[3].is_err(),
        "old epoch full with older tick must be stale"
    );
    assert!(
        outcomes[4].is_err(),
        "old epoch divergent same-tick full must be rejected"
    );
    assert!(
        outcomes[4]
            .as_ref()
            .unwrap_err()
            .contains("authoritative state changed within a confirmed tick"),
        "unexpected same-tick error: {:?}",
        outcomes[4]
    );
    assert!(
        outcomes[5].is_err() && outcomes[6].is_err(),
        "delayed old full and old delta after resync must be rejected"
    );
    assert_eq!(client.confirmed(), Some(epoch1.latest()));
    assert_eq!(client.accepted_ticks, [2, 4, 4]);
    assert_eq!(client.rejected.len(), 5);
    let stats = network.s2c.stats();
    assert!(
        stats.reordered > 0,
        "scripted queue must reorder: {stats:?}"
    );
    assert!(stats.max_depth <= profile.capacity);
    assert_eq!(stats.pending, 0);
}

#[test]
fn bounded_queues_drop_and_recover_with_bounded_retries() {
    let config = SnapshotSessionConfig {
        c2s: FaultProfile::congested(QUALIFICATION_SEED ^ 0x0505),
        s2c: FaultProfile::congested(QUALIFICATION_SEED ^ 0x0606),
        final_tick: 8,
        max_history: 8,
        publish_every: 3,
        retry_after: 1,
        max_retries: 160,
        max_steps: 800,
    };
    let summary = run_faulty_snapshot_session(&config);
    assert_eq!(summary.client_tick, summary.final_tick);
    assert_eq!(summary.client_crc, summary.final_crc);
    assert!(summary.up_to_date_seen);
    assert!(summary.retries < config.max_retries);
    assert!(
        summary.c2s.dropped_full > 0 || summary.s2c.dropped_full > 0,
        "congested bounded queues must drop frames: {summary:?}"
    );
    assert!(summary.c2s.max_depth <= config.c2s.capacity);
    assert!(summary.s2c.max_depth <= config.s2c.capacity);
    assert_eq!(summary.c2s.pending, 0);
    assert_eq!(summary.s2c.pending, 0);
    assert!(
        summary
            .accepted_ticks
            .windows(2)
            .all(|pair| pair[0] <= pair[1]),
        "accepted ticks must never regress: {:?}",
        summary.accepted_ticks
    );
}

#[test]
fn seeded_snapshot_session_is_reproducible() {
    let config = lossy_snapshot_config(QUALIFICATION_SEED ^ 0x0707);
    let first = run_faulty_snapshot_session(&config);
    let second = run_faulty_snapshot_session(&config);
    assert_eq!(
        first, second,
        "same seed must produce identical qualification trace"
    );

    let mut other_config = config;
    other_config.c2s.seed ^= 0xDEAD_BEEF;
    other_config.s2c.seed ^= 0xCAFE_F00D;
    let other = run_faulty_snapshot_session(&other_config);
    assert_eq!(other.client_tick, other.final_tick);
    assert_eq!(other.client_crc, other.final_crc);
    assert_ne!(
        first, other,
        "different seeds should produce a different fault trace"
    );
}

// ---------------------------------------------------------------------------
// Authenticated snapshot/prediction qualification
// ---------------------------------------------------------------------------

fn persistent_last(path: &Path, key: &ReplicationKey) -> Option<u64> {
    PersistentWatermark::load(path, key)
        .expect("load persistent watermark")
        .last()
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one deterministic run covers keyed full/delta/up-to-date, prediction ack, replay, tamper, wrong key, divergent full and nonce block rollover"
)]
fn keyed_snapshot_and_prediction_frames_survive_faults() {
    let dir = TempDir::new("keyed-session");
    let nonce_path = dir.path().join("server.auth.nonce");
    let watermark_path = dir.path().join("client.auth.watermark");
    let key = ReplicationKey::from_bytes([0x7a; 32]);
    let other = ReplicationKey::from_bytes([0x7b; 32]);
    let block_size = 5_u64;
    let seed = 10_000_u64;
    let counter =
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, seed, block_size).expect("nonce");
    let mut server = SimServer::new(8, MAX_BYTES, Some(key.clone()), Some(counter));
    let mut client = SnapshotClient::keyed(&watermark_path, key.clone());
    let mut network = FaultNetwork::new(
        FaultProfile::lossy(QUALIFICATION_SEED ^ 0x1101),
        FaultProfile::lossy(QUALIFICATION_SEED ^ 0x1202),
    );
    server.publish(scene_snapshot(0, 1));

    // Phase A: signed snapshot replies (Full, Delta, UpToDate) through faults.
    let mut next_tick = 2_u64;
    let snapshot_final = 8_u64;
    let publish_every = 4_u64;
    let retry_after = 2_u64;
    let max_retries = 80_usize;
    let mut retries = 0_usize;
    let mut last_request = 0_u64;
    let mut steps = 0_u64;
    let mut accepted_snapshot_frames: Vec<(Vec<u8>, SnapshotKind)> = Vec::new();
    network.send_request(client.request());
    loop {
        while next_tick <= snapshot_final && network.now >= (next_tick - 1) * publish_every {
            server.publish(scene_snapshot(0, next_tick));
            next_tick += 1;
        }
        while let Some(packet) = network.pop_request() {
            let frame = server.snapshot_reply(&packet.payload);
            network.send_reply(frame.bytes);
        }
        while let Some(packet) = network.pop_reply() {
            let bytes = packet.payload;
            if let Ok(kind) = client.handle_snapshot(&bytes) {
                accepted_snapshot_frames.push((bytes, kind));
            }
        }
        let all_published = next_tick > snapshot_final;
        let confirmed_latest = client.confirmed() == Some(server.latest());
        let up_to_date = client.last_up_to_date_tick == Some(snapshot_final);
        let drained = network.c2s.pending() == 0 && network.s2c.pending() == 0;
        if all_published && confirmed_latest && up_to_date && drained {
            break;
        }
        assert!(steps < 500, "keyed snapshot phase did not converge");
        let settled = all_published && confirmed_latest && up_to_date;
        if !settled && network.now >= last_request + retry_after && retries < max_retries {
            network.send_request(client.request());
            retries += 1;
            last_request = network.now;
        }
        network.advance();
        steps += 1;
    }
    assert_eq!(client.confirmed(), Some(server.latest()));
    assert!(retries < max_retries);
    assert!(
        !client.rejected.is_empty(),
        "lossy/reordered signed frames should see replay rejects"
    );
    assert!(
        accepted_snapshot_frames
            .iter()
            .any(|(_, kind)| *kind == SnapshotKind::Full)
    );
    assert!(
        accepted_snapshot_frames
            .iter()
            .any(|(_, kind)| *kind == SnapshotKind::Delta)
    );
    assert!(
        accepted_snapshot_frames
            .iter()
            .any(|(_, kind)| *kind == SnapshotKind::UpToDate)
    );
    assert!(
        client
            .accepted_nonces
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    let last_after_snapshots = *client.accepted_nonces.last().unwrap();
    assert_eq!(client.persistent_last(), Some(last_after_snapshots));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(last_after_snapshots)
    );
    let (c2s_stats, s2c_stats) = network.stats();
    assert!(c2s_stats.lost > 0 || s2c_stats.lost > 0);
    assert!(c2s_stats.duplicated > 0 || s2c_stats.duplicated > 0);
    assert!(c2s_stats.reordered > 0 || s2c_stats.reordered > 0);
    assert!(c2s_stats.max_depth <= 4 && s2c_stats.max_depth <= 4);

    // An old accepted signed frame is rejected by the persistent watermark.
    let (old_snapshot, old_kind) = accepted_snapshot_frames[0].clone();
    assert!(matches!(old_kind, SnapshotKind::Full));
    let error = client.handle_snapshot(&old_snapshot).unwrap_err();
    assert!(
        error.contains("replay"),
        "old accepted snapshot must be replay-rejected: {error}"
    );
    assert_eq!(client.persistent_last(), Some(last_after_snapshots));

    // A frame with a fresh (higher) nonce but tampered tag is rejected by tag
    // verification without advancing the watermark.
    let (mut tampered, _) = accepted_snapshot_frames.last().cloned().unwrap();
    tampered[AUTHENTICATED_HEADER.len()..AUTHENTICATED_HEADER.len() + 8]
        .copy_from_slice(&(last_after_snapshots + 1).to_be_bytes());
    tampered[AUTHENTICATED_HEADER.len() + 8] ^= 0x80;
    let error = client.handle_snapshot(&tampered).unwrap_err();
    assert!(
        error.contains("authentication"),
        "tampered snapshot tag must fail auth: {error}"
    );
    assert_eq!(client.persistent_last(), Some(last_after_snapshots));

    // A frame signed by another key is rejected without advancing.
    let wrong_nonce = server.next_nonce();
    let mut wrong_key_frame = Vec::new();
    other
        .sign(wrong_nonce, owned_full(server.latest().clone()))
        .expect("sign wrong key")
        .write_frame(&mut wrong_key_frame, MAX_BYTES)
        .expect("write wrong key frame");
    let error = client.handle_snapshot(&wrong_key_frame).unwrap_err();
    assert!(
        error.contains("authentication"),
        "wrong-key snapshot must fail auth: {error}"
    );
    assert_eq!(client.persistent_last(), Some(last_after_snapshots));

    // A validly signed divergent full snapshot for the confirmed tick must not
    // overwrite the authoritative state and must not advance the watermark.
    let divergent_nonce = server.next_nonce();
    let divergent = scene_snapshot(1, snapshot_final);
    let mut divergent_frame = Vec::new();
    key.sign(divergent_nonce, owned_full(divergent))
        .expect("sign divergent full")
        .write_frame(&mut divergent_frame, MAX_BYTES)
        .expect("write divergent full");
    let error = client.handle_snapshot(&divergent_frame).unwrap_err();
    assert!(
        error.contains("authoritative state changed within a confirmed tick"),
        "unexpected divergent full error: {error}"
    );
    assert_eq!(client.confirmed(), Some(server.latest()));
    assert_eq!(client.persistent_last(), Some(last_after_snapshots));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(last_after_snapshots)
    );

    // Phase B: signed prediction replies with advancing acknowledgements,
    // driven by the first-class AuthenticatedPredictionClient.
    let registry = ComponentRegistry::default();
    let mut prediction_client =
        AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &watermark_path)
            .expect("prediction client persistent watermark");
    assert_eq!(prediction_client.last_nonce(), Some(last_after_snapshots));
    assert_eq!(
        prediction_client.persistent_last(),
        Some(last_after_snapshots)
    );
    assert_eq!(prediction_client.baseline(), SnapshotBaseline::Full);
    assert_eq!(prediction_client.confirmed_state(), None);
    assert_eq!(prediction_client.applied_input(), (0, 0));
    let prediction_request = |client: &AuthenticatedPredictionClient| {
        let mut bytes = Vec::new();
        PredictionUpdate::write_request(client.baseline(), &mut bytes)
            .expect("encode authenticated prediction request");
        bytes
    };
    let prediction_start = network.now;
    let mut next_prediction_tick = snapshot_final + 1;
    let prediction_final = 12_u64;
    let prediction_publish_every = 3_u64;
    let mut prediction_retries = 0_usize;
    let mut prediction_last_request = prediction_start;
    let mut prediction_steps = 0_u64;
    let mut accepted_prediction_frames: Vec<Vec<u8>> = Vec::new();
    let mut accepted_prediction_nonces: Vec<u64> = Vec::new();
    let mut accepted_prediction_state_ticks: Vec<u64> = Vec::new();
    let mut accepted_prediction_acks: Vec<(u64, u64)> = Vec::new();
    network.send_request(prediction_request(&prediction_client));
    loop {
        while next_prediction_tick <= prediction_final
            && network.now
                >= prediction_start
                    + (next_prediction_tick - snapshot_final - 1) * prediction_publish_every
        {
            server.publish(scene_snapshot(0, next_prediction_tick));
            match next_prediction_tick {
                10 => server.set_applied(1, 10),
                12 => server.set_applied(2, 12),
                _ => {}
            }
            next_prediction_tick += 1;
        }
        while let Some(packet) = network.pop_request() {
            let frame = server.prediction_reply(&packet.payload);
            network.send_reply(frame.bytes);
        }
        while let Some(packet) = network.pop_reply() {
            let bytes = packet.payload;
            let mut reader = bytes.as_slice();
            if prediction_client
                .accept_frame(&mut reader, MAX_BYTES, &registry, 8)
                .is_ok()
            {
                accepted_prediction_frames.push(bytes);
                accepted_prediction_nonces.push(
                    prediction_client
                        .last_nonce()
                        .expect("accepted prediction nonce"),
                );
                accepted_prediction_state_ticks.push(
                    prediction_client
                        .state_tick()
                        .expect("accepted prediction tick"),
                );
                accepted_prediction_acks.push(prediction_client.applied_input());
            }
        }
        let expected_state = Some((server.latest().tick, server.latest().state_crc32c));
        let all_published = next_prediction_tick > prediction_final;
        let confirmed_latest = prediction_client.confirmed_state() == expected_state;
        let ack_latest =
            prediction_client.applied_input() == server.applied && server.applied == (2, 12);
        let drained = network.c2s.pending() == 0 && network.s2c.pending() == 0;
        if all_published && confirmed_latest && ack_latest && drained {
            break;
        }
        assert!(
            prediction_steps < 700,
            "keyed prediction phase did not converge: client={:?}, server={:?}, ack={:?}, applied={:?}, links=({}, {})",
            prediction_client.confirmed_state(),
            Some((server.latest().tick, server.latest().state_crc32c)),
            prediction_client.applied_input(),
            server.applied,
            network.c2s.pending(),
            network.s2c.pending()
        );
        let settled = all_published && confirmed_latest && ack_latest;
        if !settled
            && network.now >= prediction_last_request + retry_after
            && prediction_retries < 120
        {
            network.send_request(prediction_request(&prediction_client));
            prediction_retries += 1;
            prediction_last_request = network.now;
        }
        network.advance();
        prediction_steps += 1;
    }
    let expected_state = (server.latest().tick, server.latest().state_crc32c);
    assert_eq!(prediction_client.confirmed_state(), Some(expected_state));
    assert_eq!(prediction_client.applied_input(), (2, 12));
    assert!(prediction_retries < 120);
    assert!(!accepted_prediction_frames.is_empty());
    assert!(
        server
            .generated_nonces
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    let combined_accepted_nonces: Vec<u64> = client
        .accepted_nonces
        .iter()
        .copied()
        .chain(accepted_prediction_nonces.iter().copied())
        .collect();
    assert!(
        combined_accepted_nonces
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    assert!(
        accepted_prediction_nonces
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    assert!(
        accepted_prediction_state_ticks
            .windows(2)
            .all(|pair| pair[0] <= pair[1])
    );
    assert!(accepted_prediction_acks.windows(2).all(|pair| {
        pair[0].0 < pair[1].0 || (pair[0].0 == pair[1].0 && pair[0].1 == pair[1].1)
    }));
    let final_accepted_nonce = *accepted_prediction_nonces.last().unwrap();
    assert_eq!(prediction_client.last_nonce(), Some(final_accepted_nonce));
    assert_eq!(
        prediction_client.persistent_last(),
        Some(final_accepted_nonce)
    );
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(final_accepted_nonce)
    );
    assert!(*server.generated_nonces.last().unwrap() >= final_accepted_nonce);
    let generation_count = server.generated_nonces.len();
    assert!(
        generation_count > usize::try_from(block_size).unwrap(),
        "faults/retries must exhaust the first nonce block: {generation_count} replies"
    );

    // Replay of an accepted prediction frame is rejected by the persistent watermark.
    let old_prediction = accepted_prediction_frames[0].clone();
    let mut old_prediction_reader = old_prediction.as_slice();
    let error = prediction_client
        .accept_frame(&mut old_prediction_reader, MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(
        error.to_string().contains("replay"),
        "old accepted prediction must be replay-rejected: {error}"
    );
    assert_eq!(prediction_client.last_nonce(), Some(final_accepted_nonce));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(final_accepted_nonce)
    );

    // A freshly signed prediction reply with a stale acknowledgement is
    // rejected before applying state or advancing the watermark.
    let stale_ack_nonce = server.next_nonce();
    let stale_ack = PredictionUpdate {
        applied_sequence: 1,
        applied_tick: 10,
        state_tick: prediction_final,
        update: SnapshotUpdate::UpToDate,
    };
    let mut stale_ack_frame = Vec::new();
    stale_ack
        .write_authenticated_frame(&mut stale_ack_frame, stale_ack_nonce, &key, MAX_BYTES)
        .expect("write stale ack prediction");
    let mut stale_ack_reader = stale_ack_frame.as_slice();
    let error = prediction_client
        .accept_frame(&mut stale_ack_reader, MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(
        error.to_string().contains("stale prediction reply"),
        "stale prediction ack must be rejected: {error}"
    );
    assert_eq!(prediction_client.last_nonce(), Some(final_accepted_nonce));
    assert_eq!(
        prediction_client.persistent_last(),
        Some(final_accepted_nonce)
    );
    assert_eq!(prediction_client.applied_input(), (2, 12));
    assert_eq!(prediction_client.confirmed_state(), Some(expected_state));

    // Tampered and wrong-key prediction replies fail authentication and leave
    // state and persistent watermark untouched.
    let current_prediction = PredictionUpdate {
        applied_sequence: 2,
        applied_tick: 12,
        state_tick: 12,
        update: SnapshotUpdate::UpToDate,
    };
    let tampered_prediction_nonce = server.next_nonce();
    let mut tampered_prediction = Vec::new();
    current_prediction
        .write_authenticated_frame(
            &mut tampered_prediction,
            tampered_prediction_nonce,
            &key,
            MAX_BYTES,
        )
        .expect("write prediction for tamper");
    tampered_prediction[AUTHENTICATED_PREDICTION_HEADER.len() + 24 + 8] ^= 0x80;
    let mut tampered_reader = tampered_prediction.as_slice();
    let error = prediction_client
        .accept_frame(&mut tampered_reader, MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(
        error.to_string().contains("authentication"),
        "tampered prediction tag must fail auth: {error}"
    );
    assert_eq!(prediction_client.last_nonce(), Some(final_accepted_nonce));
    assert_eq!(
        prediction_client.persistent_last(),
        Some(final_accepted_nonce)
    );
    assert_eq!(prediction_client.applied_input(), (2, 12));
    let wrong_prediction_nonce = server.next_nonce();
    let mut wrong_prediction = Vec::new();
    current_prediction
        .write_authenticated_frame(
            &mut wrong_prediction,
            wrong_prediction_nonce,
            &other,
            MAX_BYTES,
        )
        .expect("write wrong-key prediction");
    let mut wrong_reader = wrong_prediction.as_slice();
    let error = prediction_client
        .accept_frame(&mut wrong_reader, MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(
        error.to_string().contains("authentication"),
        "wrong-key prediction must fail auth: {error}"
    );
    assert_eq!(prediction_client.last_nonce(), Some(final_accepted_nonce));
    assert_eq!(
        prediction_client.persistent_last(),
        Some(final_accepted_nonce)
    );
    assert_eq!(prediction_client.applied_input(), (2, 12));
    assert_eq!(prediction_client.confirmed_state(), Some(expected_state));
    assert!(
        *server.generated_nonces.last().unwrap() > final_accepted_nonce,
        "rejected signed replies must consume server nonces above the accepted watermark"
    );
    assert!(
        server
            .generated_nonces
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );

    // The server nonce high-water file rolled to a second block and remains valid.
    let rolled = ServerNonceCounter::read_reserved_block(&nonce_path, &key)
        .expect("read server nonce file")
        .expect("server nonce block");
    assert!(
        rolled.base >= seed + block_size,
        "nonce file did not roll: {rolled:?}"
    );
    assert!(rolled.end > rolled.base);
    assert_eq!(
        std::fs::metadata(&nonce_path)
            .expect("nonce metadata")
            .len(),
        SERVER_NONCE_BYTES as u64
    );
    let _ = network.stats();
}

#[expect(
    clippy::too_many_lines,
    reason = "one scripted reconnect covers persistent snapshot and prediction watermark semantics across client sessions"
)]
#[test]
fn persistent_keyed_watermark_survives_reconnect() {
    let dir = TempDir::new("keyed-reconnect");
    let nonce_path = dir.path().join("server.auth.nonce");
    let watermark_path = dir.path().join("client.auth.watermark");
    let key = ReplicationKey::from_bytes([0x7c; 32]);
    let counter = ServerNonceCounter::load_or_reserve(&nonce_path, &key, 20_000, 8).expect("nonce");
    let mut server = SimServer::new(8, MAX_BYTES, Some(key.clone()), Some(counter));
    for tick in 1..=2 {
        server.publish(scene_snapshot(0, tick));
    }
    let profile = FaultProfile::scripted(QUALIFICATION_SEED ^ 0x1303, 8);
    let mut network = FaultNetwork::new(profile, profile);

    let mut first = SnapshotClient::keyed(&watermark_path, key.clone());
    let old_frame = server.snapshot_reply(&first.request());
    assert_eq!(old_frame.kind, SnapshotKind::Full);
    let old_nonce = old_frame.nonce.expect("signed nonce");
    network.send_reply_with_latency(old_frame.bytes.clone(), 0);
    let delivered = network.pop_reply().expect("old full frame delivered");
    assert_eq!(
        first.handle_snapshot(&delivered.payload),
        Ok(SnapshotKind::Full)
    );
    assert_eq!(first.persistent_last(), Some(old_nonce));
    assert_eq!(persistent_last(&watermark_path, &key), Some(old_nonce));

    // A fresh process reloads the persistent watermark and replays the old frame.
    let mut second = SnapshotClient::keyed(&watermark_path, key.clone());
    let error = second.handle_snapshot(&old_frame.bytes).unwrap_err();
    assert!(
        error.contains("persistent replay") || error.contains("replay"),
        "second session must reject persisted replay: {error}"
    );
    assert_eq!(second.persistent_last(), Some(old_nonce));
    assert_eq!(second.confirmed(), None);

    // A fresh higher-nonce signed reply is accepted and advances the file.
    server.publish(scene_snapshot(0, 3));
    let fresh_frame = server.snapshot_reply(&second.request());
    assert_eq!(fresh_frame.kind, SnapshotKind::Full);
    let fresh_nonce = fresh_frame.nonce.expect("signed nonce");
    assert!(fresh_nonce > old_nonce);
    network.send_reply_with_latency(fresh_frame.bytes, 0);
    let delivered = network.pop_reply().expect("fresh full delivered");
    assert_eq!(
        second.handle_snapshot(&delivered.payload),
        Ok(SnapshotKind::Full)
    );
    assert_eq!(second.persistent_last(), Some(fresh_nonce));
    assert_eq!(persistent_last(&watermark_path, &key), Some(fresh_nonce));
    assert_eq!(second.confirmed(), Some(server.latest()));

    // A fresh AuthenticatedPredictionClient reloads the shared persistent
    // watermark and accepts a signed prediction reply in the new session.
    let registry = ComponentRegistry::default();
    server.publish(scene_snapshot(0, 4));
    server.set_applied(1, 4);
    let mut predictor =
        AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &watermark_path)
            .expect("prediction client persistent watermark");
    assert_eq!(predictor.last_nonce(), Some(fresh_nonce));
    assert_eq!(predictor.persistent_last(), Some(fresh_nonce));
    assert_eq!(predictor.baseline(), SnapshotBaseline::Full);
    let mut request = Vec::new();
    PredictionUpdate::write_request(predictor.baseline(), &mut request)
        .expect("encode prediction request");
    let prediction = server.prediction_reply(&request);
    assert_eq!(prediction.kind, SnapshotKind::Full);
    let prediction_nonce = prediction.nonce.expect("signed prediction nonce");
    assert!(prediction_nonce > fresh_nonce);
    network.send_reply_with_latency(prediction.bytes.clone(), 0);
    let delivered = network.pop_reply().expect("prediction delivered");
    let scene = predictor
        .accept_frame(&mut delivered.payload.as_slice(), MAX_BYTES, &registry, 8)
        .expect("new session must accept fresh signed prediction")
        .expect("full prediction scene");
    let player = scene
        .resolve(&ObjectId("player".into()))
        .expect("player object");
    assert_eq!(
        scene
            .graph
            .local(player)
            .expect("player transform")
            .translation
            .x,
        1.0
    );
    let expected = scene_snapshot(0, 4);
    assert_eq!(
        predictor.confirmed_state(),
        Some((expected.tick, expected.state_crc32c))
    );
    assert_eq!(predictor.applied_input(), (1, 4));
    assert_eq!(predictor.last_nonce(), Some(prediction_nonce));
    assert_eq!(predictor.persistent_last(), Some(prediction_nonce));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(prediction_nonce)
    );
    let mut replay_reader = delivered.payload.as_slice();
    let error = predictor
        .accept_frame(&mut replay_reader, MAX_BYTES, &registry, 8)
        .unwrap_err();
    assert!(
        error.to_string().contains("replay"),
        "prediction replay in new session must be rejected: {error}"
    );
    assert_eq!(predictor.last_nonce(), Some(prediction_nonce));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(prediction_nonce)
    );
}

// ---------------------------------------------------------------------------
// Generic authenticated character/checkpoint records through lossy/reordering links
// ---------------------------------------------------------------------------

fn character_prefix(sequence: u64, applied_tick: u64) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(16);
    prefix.extend_from_slice(&sequence.to_be_bytes());
    prefix.extend_from_slice(&applied_tick.to_be_bytes());
    prefix
}

fn checkpoint_prefix(tick: u64, sequence: u64, applied_tick: u64) -> Vec<u8> {
    let mut prefix = Vec::with_capacity(24);
    prefix.extend_from_slice(&tick.to_be_bytes());
    prefix.extend_from_slice(&sequence.to_be_bytes());
    prefix.extend_from_slice(&applied_tick.to_be_bytes());
    prefix
}

fn character_body(state_tick: u64, sequence: u64, applied_tick: u64) -> Vec<u8> {
    let snapshot = scene_snapshot(0, state_tick);
    let mut body = Vec::new();
    snapshot
        .write_frame(&mut body, MAX_BYTES)
        .expect("write character snapshot body");
    let json = serde_json::to_vec(&serde_json::json!({
        "physics": {"tick": state_tick},
        "input": {"sequence": sequence, "applied_tick": applied_tick},
    }))
    .expect("character json body");
    body.extend_from_slice(
        &u32::try_from(json.len())
            .expect("json length")
            .to_be_bytes(),
    );
    body.extend_from_slice(&json);
    body
}

fn checkpoint_payload(tick: u64) -> Vec<u8> {
    format!("VXSL\x01 checkpoint slot at tick {tick}").into_bytes()
}

fn decode_character_payload(payload: &[u8]) -> Result<(TickSnapshot, (u64, u64)), String> {
    let mut reader = payload;
    let snapshot = TickSnapshot::read_frame(&mut reader, MAX_BYTES)
        .map_err(|error| format!("character snapshot body: {error}"))?;
    let mut length = [0; 4];
    reader
        .read_exact(&mut length)
        .map_err(|error| format!("character json length: {error}"))?;
    let length = u32::from_be_bytes(length) as usize;
    if length == 0 || length > MAX_BYTES || reader.len() != length {
        return Err("character json body length mismatch".into());
    }
    let mut json = vec![0; length];
    reader
        .read_exact(&mut json)
        .map_err(|error| format!("character json body: {error}"))?;
    let value: serde_json::Value =
        serde_json::from_slice(&json).map_err(|error| format!("character json: {error}"))?;
    let sequence = value["input"]["sequence"]
        .as_u64()
        .ok_or("character body missing input sequence")?;
    let applied_tick = value["input"]["applied_tick"]
        .as_u64()
        .ok_or("character body missing applied tick")?;
    let physics_tick = value["physics"]["tick"]
        .as_u64()
        .ok_or("character body missing physics tick")?;
    if physics_tick != snapshot.tick {
        return Err("character body physics tick disagrees with snapshot".into());
    }
    Ok((snapshot, (sequence, applied_tick)))
}

/// Validates family prefix/payload before any watermark movement and returns
/// `(sequence, state_tick, applied_tick, payload)`.
fn validate_record_family(
    kind: AuthenticatedRecordKind,
    prefix: &[u8],
    payload: &[u8],
) -> Result<(u64, u64, u64, Vec<u8>), String> {
    match kind {
        AuthenticatedRecordKind::Character => {
            if prefix.len() != kind.prefix_len() {
                return Err("character prefix length".into());
            }
            let sequence =
                authenticated_prefix_u64(prefix, 0).map_err(|error| error.to_string())?;
            let applied_tick =
                authenticated_prefix_u64(prefix, 8).map_err(|error| error.to_string())?;
            if payload.is_empty() {
                return Err("empty character body".into());
            }
            let (snapshot, (body_sequence, body_applied)) = decode_character_payload(payload)?;
            if (sequence == 0) != (applied_tick == 0)
                || body_sequence != sequence
                || body_applied != applied_tick
                || applied_tick > snapshot.tick
            {
                return Err("inconsistent character prefix or body ticks".into());
            }
            Ok((sequence, snapshot.tick, applied_tick, payload.to_vec()))
        }
        AuthenticatedRecordKind::Checkpoint => {
            if prefix.len() != kind.prefix_len() {
                return Err("checkpoint prefix length".into());
            }
            let tick = authenticated_prefix_u64(prefix, 0).map_err(|error| error.to_string())?;
            let sequence =
                authenticated_prefix_u64(prefix, 8).map_err(|error| error.to_string())?;
            let applied_tick =
                authenticated_prefix_u64(prefix, 16).map_err(|error| error.to_string())?;
            if payload.is_empty() || !payload.starts_with(b"VXSL\x01") {
                return Err("empty or malformed checkpoint payload".into());
            }
            if applied_tick > tick || (sequence == 0) != (applied_tick == 0) {
                return Err("inconsistent checkpoint prefix ticks".into());
            }
            Ok((sequence, tick, applied_tick, payload.to_vec()))
        }
        _ => Err("unexpected record kind".into()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RecordReceipt {
    kind: AuthenticatedRecordKind,
    nonce: u64,
    sequence: u64,
    state_tick: u64,
    applied_tick: u64,
    payload: Vec<u8>,
}

struct RecordClient {
    key: ReplicationKey,
    watermark: NonceWatermark,
    persistent: PersistentWatermark,
    accepted: Vec<RecordReceipt>,
    rejected: Vec<String>,
}

impl RecordClient {
    fn new(path: &Path, key: ReplicationKey) -> Self {
        let persistent = PersistentWatermark::load(path, &key).expect("load persistent watermark");
        let watermark = NonceWatermark::from_last(persistent.last());
        Self {
            key,
            watermark,
            persistent,
            accepted: Vec::new(),
            rejected: Vec::new(),
        }
    }

    fn reject(&mut self, message: String) -> String {
        self.rejected.push(message.clone());
        message
    }

    fn handle(
        &mut self,
        kind: AuthenticatedRecordKind,
        bytes: &[u8],
    ) -> Result<RecordReceipt, String> {
        let mut reader = bytes;
        let record = match read_authenticated_record(&mut reader, kind, MAX_BYTES) {
            Ok(record) => record,
            Err(error) => return Err(self.reject(format!("decode {kind:?}: {error}"))),
        };
        if !self.key.verify_record(kind, &record) {
            return Err(self.reject(format!(
                "tag/domain mismatch for {kind:?} nonce {}",
                record.nonce
            )));
        }
        let (sequence, state_tick, applied_tick, payload) =
            match validate_record_family(kind, &record.prefix, &record.payload) {
                Ok(validated) => validated,
                Err(error) => return Err(self.reject(format!("invalid {kind:?}: {error}"))),
            };
        if self
            .watermark
            .last()
            .is_some_and(|last| record.nonce <= last)
        {
            return Err(self.reject(format!(
                "replay nonce {} (watermark {:?})",
                record.nonce,
                self.watermark.last()
            )));
        }
        if self
            .persistent
            .last()
            .is_some_and(|last| record.nonce <= last)
        {
            return Err(self.reject(format!("persistent replay nonce {}", record.nonce)));
        }
        if let Err(error) = self.watermark.accept(record.nonce) {
            return Err(self.reject(format!("watermark: {error}")));
        }
        if let Err(error) = self.persistent.accept(record.nonce) {
            return Err(self.reject(format!("persistent watermark: {error}")));
        }
        let receipt = RecordReceipt {
            kind,
            nonce: record.nonce,
            sequence,
            state_tick,
            applied_tick,
            payload,
        };
        self.accepted.push(receipt.clone());
        Ok(receipt)
    }
}

fn record_kind_for_frame(bytes: &[u8]) -> AuthenticatedRecordKind {
    if bytes.starts_with(&AUTHENTICATED_CHARACTER_HEADER) {
        AuthenticatedRecordKind::Character
    } else if bytes.starts_with(&AUTHENTICATED_CHECKPOINT_HEADER) {
        AuthenticatedRecordKind::Checkpoint
    } else {
        panic!("unknown outbound authenticated record header: {bytes:?}");
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one qualification run covers both record families, lossy/reordered link, per-family validation failures, replay and the persistent new-session watermark"
)]
fn keyed_character_and_checkpoint_records_share_watermark() {
    let dir = TempDir::new("records");
    let nonce_path = dir.path().join("server.auth.nonce");
    let watermark_path = dir.path().join("client.auth.watermark");
    let key = ReplicationKey::from_bytes([0x7d; 32]);
    let other = ReplicationKey::from_bytes([0x7e; 32]);
    let block_size = 6_u64;
    let seed = 30_000_u64;
    let counter =
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, seed, block_size).expect("nonce");
    let mut server = SimServer::new(8, MAX_BYTES, Some(key.clone()), Some(counter));
    let mut client = RecordClient::new(&watermark_path, key.clone());
    let mut network = FaultNetwork::new(
        FaultProfile::lossy(QUALIFICATION_SEED ^ 0x1404),
        FaultProfile::lossy(QUALIFICATION_SEED ^ 0x1505),
    );

    // Build valid character and checkpoint records and send them through the
    // seeded lossy/duplicating/reordering downlink.
    let mut expected_persistent: Option<u64> = None;
    let mut accepted_character = 0_usize;
    let mut accepted_checkpoint = 0_usize;
    for index in 1..=6_u64 {
        let (chars, _) = server.signed_record(
            AuthenticatedRecordKind::Character,
            &character_prefix(index - 1, index),
            &character_body(index, index - 1, index),
        );
        network.send_reply(chars);
        let (checkpoints, _) = server.signed_record(
            AuthenticatedRecordKind::Checkpoint,
            &checkpoint_prefix(index, index - 1, index),
            &checkpoint_payload(index),
        );
        network.send_reply(checkpoints);
        // Drain between waves so the bounded queue exercises latency,
        // duplication and reordering rather than dropping nearly every frame.
        for _ in 0..3 {
            drain_valid_records(
                &mut network,
                &mut client,
                &watermark_path,
                &key,
                &mut expected_persistent,
                &mut accepted_character,
                &mut accepted_checkpoint,
            );
            network.advance();
        }
    }
    let mut steps = 0_u64;
    while network.s2c.pending() > 0 {
        drain_valid_records(
            &mut network,
            &mut client,
            &watermark_path,
            &key,
            &mut expected_persistent,
            &mut accepted_character,
            &mut accepted_checkpoint,
        );
        if network.s2c.pending() == 0 {
            break;
        }
        network.advance();
        steps += 1;
        assert!(steps < 100, "valid record batch did not drain");
    }
    assert!(
        accepted_character > 0,
        "at least one character record must be accepted"
    );
    assert!(
        accepted_checkpoint > 0,
        "at least one checkpoint record must be accepted"
    );
    assert!(
        client
            .accepted
            .windows(2)
            .all(|pair| pair[0].nonce < pair[1].nonce),
        "accepted nonces must strictly increase"
    );
    let valid_stats = network.s2c.stats();
    assert!(
        valid_stats.lost > 0,
        "seeded link must drop valid records: {valid_stats:?}"
    );
    assert!(
        valid_stats.duplicated > 0,
        "seeded link must duplicate valid records: {valid_stats:?}"
    );
    assert!(
        valid_stats.reordered > 0,
        "seeded link must reorder valid records: {valid_stats:?}"
    );
    assert!(valid_stats.max_depth <= 4);
    assert_eq!(valid_stats.pending, 0);

    // Invalid but validly signed records exercise tag/prefix/payload validation
    // before any watermark move. They are delivered through the same link with
    // explicit latencies so each one is observed.
    let mut invalid_frames = BTreeSet::new();
    let mut invalid_list = Vec::new();
    let mut add_invalid = |bytes: Vec<u8>| {
        assert!(invalid_frames.insert(bytes.clone()));
        invalid_list.push(bytes);
    };
    let (empty_character, _) = server.signed_record(
        AuthenticatedRecordKind::Character,
        &character_prefix(7, 7),
        &[],
    );
    add_invalid(empty_character);
    let (empty_checkpoint, _) = server.signed_record(
        AuthenticatedRecordKind::Checkpoint,
        &checkpoint_prefix(7, 7, 7),
        &[],
    );
    add_invalid(empty_checkpoint);
    let (bad_checkpoint_ticks, _) = server.signed_record(
        AuthenticatedRecordKind::Checkpoint,
        &checkpoint_prefix(2, 1, 3),
        &checkpoint_payload(2),
    );
    add_invalid(bad_checkpoint_ticks);
    let (bad_checkpoint_zero, _) = server.signed_record(
        AuthenticatedRecordKind::Checkpoint,
        &checkpoint_prefix(2, 0, 2),
        &checkpoint_payload(2),
    );
    add_invalid(bad_checkpoint_zero);
    let (bad_character_ticks, _) = server.signed_record(
        AuthenticatedRecordKind::Character,
        &character_prefix(1, 4),
        &character_body(3, 1, 4),
    );
    add_invalid(bad_character_ticks);
    let (bad_character_zero, _) = server.signed_record(
        AuthenticatedRecordKind::Character,
        &character_prefix(1, 0),
        &character_body(3, 1, 0),
    );
    add_invalid(bad_character_zero);
    let wrong_nonce = server.next_nonce();
    let mut wrong_key_frame = Vec::new();
    write_authenticated_record(
        &mut wrong_key_frame,
        AuthenticatedRecordKind::Character,
        &character_prefix(8, 8),
        wrong_nonce,
        &character_body(8, 8, 8),
        &other,
        MAX_BYTES,
    )
    .expect("wrong key frame");
    add_invalid(wrong_key_frame);
    let (mut tampered, _) = server.signed_record(
        AuthenticatedRecordKind::Checkpoint,
        &checkpoint_prefix(8, 8, 8),
        &checkpoint_payload(8),
    );
    tampered[13] ^= 0x80;
    add_invalid(tampered);
    let invalid_count = invalid_frames.len();
    assert!(invalid_count >= 8);

    let bytes_before_invalid = std::fs::read(&watermark_path).expect("watermark bytes");
    let rejected_before = client.rejected.len();
    let accepted_before = client.accepted.len();
    let mut invalid_seen = 0_usize;
    for bytes in &invalid_list {
        network.send_reply_with_latency(bytes.clone(), 1);
        network.advance();
        while let Some(packet) = network.pop_reply() {
            assert!(
                invalid_frames.contains(&packet.payload),
                "invalid batch packet is not in the expected set"
            );
            invalid_seen += 1;
            let kind = record_kind_for_frame(&packet.payload);
            let result = client.handle(kind, &packet.payload);
            assert!(
                result.is_err(),
                "signed invalid frame must be rejected: {result:?}"
            );
            assert_eq!(
                persistent_last(&watermark_path, &key),
                expected_persistent,
                "invalid frame must not advance persistent watermark"
            );
            assert_eq!(client.watermark.last(), expected_persistent);
        }
    }
    assert_eq!(network.s2c.pending(), 0);
    assert_eq!(invalid_seen, invalid_count);
    assert_eq!(client.rejected.len(), rejected_before + invalid_count);
    assert_eq!(client.accepted.len(), accepted_before);
    assert_eq!(
        std::fs::read(&watermark_path).expect("watermark bytes after invalid"),
        bytes_before_invalid,
        "rejected records must not rewrite the persistent watermark file"
    );

    // Cross-family/domain misrouting is rejected without advancement.
    let (checkpoint_bytes, _) = server.signed_record(
        AuthenticatedRecordKind::Checkpoint,
        &checkpoint_prefix(9, 9, 9),
        &checkpoint_payload(9),
    );
    let error = client
        .handle(AuthenticatedRecordKind::Character, &checkpoint_bytes)
        .unwrap_err();
    assert!(
        error.contains("decode Character")
            || error.contains("unexpected authenticated record header"),
        "wrong family header must fail decoding: {error}"
    );
    let (character_bytes, _) = server.signed_record(
        AuthenticatedRecordKind::Character,
        &character_prefix(9, 9),
        &character_body(9, 9, 9),
    );
    let error = client
        .handle(AuthenticatedRecordKind::Checkpoint, &character_bytes)
        .unwrap_err();
    assert!(
        error.contains("decode Checkpoint")
            || error.contains("unexpected authenticated record header"),
        "wrong family header must fail decoding: {error}"
    );
    assert_eq!(persistent_last(&watermark_path, &key), expected_persistent);

    // Replay of an accepted record is rejected and does not advance the file.
    let replayed = client.accepted[0].clone();
    let replayed_bytes = {
        // Reconstruct the accepted record's wire bytes from its receipt via the
        // stored valid frames. Simpler: replay the first accepted frame captured
        // below by scanning the valid frames is not needed: encode a new record
        // with the old nonce and payload.
        let mut bytes = Vec::new();
        let replay_prefix = match replayed.kind {
            AuthenticatedRecordKind::Character => {
                character_prefix(replayed.sequence, replayed.applied_tick)
            }
            AuthenticatedRecordKind::Checkpoint => checkpoint_prefix(
                replayed.state_tick,
                replayed.sequence,
                replayed.applied_tick,
            ),
            _ => unreachable!(),
        };
        write_authenticated_record(
            &mut bytes,
            replayed.kind,
            &replay_prefix,
            replayed.nonce,
            &replayed.payload,
            &key,
            MAX_BYTES,
        )
        .expect("re-encode replay");
        bytes
    };
    let error = client.handle(replayed.kind, &replayed_bytes).unwrap_err();
    assert!(
        error.contains("replay"),
        "old nonce must be replay-rejected: {error}"
    );
    assert_eq!(persistent_last(&watermark_path, &key), expected_persistent);

    // A new process reloads NonceWatermark::from_last and persistent state.
    let mut second_session = RecordClient::new(&watermark_path, key.clone());
    let error = second_session
        .handle(replayed.kind, &replayed_bytes)
        .unwrap_err();
    assert!(
        error.contains("replay"),
        "new session must reject replay: {error}"
    );
    assert_eq!(second_session.watermark.last(), expected_persistent);
    assert_eq!(persistent_last(&watermark_path, &key), expected_persistent);
    let (fresh_bytes, fresh_nonce) = server.signed_record(
        AuthenticatedRecordKind::Character,
        &character_prefix(6, 8),
        &character_body(8, 6, 8),
    );
    let receipt = second_session
        .handle(AuthenticatedRecordKind::Character, &fresh_bytes)
        .expect("fresh higher-nonce record");
    assert_eq!(receipt.nonce, fresh_nonce);
    assert_eq!(fresh_nonce, *server.generated_nonces.last().unwrap());
    assert_eq!(second_session.persistent.last(), Some(fresh_nonce));
    assert_eq!(persistent_last(&watermark_path, &key), Some(fresh_nonce));

    // Shared server nonce allocator stayed monotonic and rolled its block.
    assert!(
        server
            .generated_nonces
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    let rolled = ServerNonceCounter::read_reserved_block(&nonce_path, &key)
        .expect("read server nonce file")
        .expect("server nonce block");
    assert!(
        rolled.base >= seed + block_size,
        "nonce file did not roll: {rolled:?}"
    );
    assert_eq!(
        std::fs::metadata(&nonce_path)
            .expect("nonce metadata")
            .len(),
        SERVER_NONCE_BYTES as u64
    );
}

// ---------------------------------------------------------------------------
// Prediction/ack client qualification through a timeout/reordering stream
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ServedPrediction {
    kind: SnapshotKind,
    state_tick: u64,
    applied: (u64, u64),
}

struct PredictionFaultStream<'a> {
    network: &'a mut FaultNetwork,
    server: &'a mut SimServer,
    request: Vec<u8>,
    reply: Vec<u8>,
    reply_pos: usize,
    deadline: u64,
    max_wait: u64,
    served: Option<ServedPrediction>,
}

impl<'a> PredictionFaultStream<'a> {
    fn new(network: &'a mut FaultNetwork, server: &'a mut SimServer, max_wait: u64) -> Self {
        Self {
            network,
            server,
            request: Vec::new(),
            reply: Vec::new(),
            reply_pos: 0,
            deadline: 0,
            max_wait,
            served: None,
        }
    }
}

impl Write for PredictionFaultStream<'_> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.request.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let request = std::mem::take(&mut self.request);
        self.network.send_request(request);
        self.deadline = self.network.now + self.max_wait;
        Ok(())
    }
}

impl Read for PredictionFaultStream<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        if self.reply_pos < self.reply.len() {
            let count = buffer.len().min(self.reply.len() - self.reply_pos);
            buffer[..count].copy_from_slice(&self.reply[self.reply_pos..self.reply_pos + count]);
            self.reply_pos += count;
            return Ok(count);
        }
        if self.served.is_some() {
            return Ok(0);
        }
        loop {
            while let Some(packet) = self.network.pop_request() {
                let frame = self.server.prediction_reply(&packet.payload);
                self.network.send_reply(frame.bytes);
            }
            if let Some(packet) = self.network.pop_reply() {
                self.reply = packet.payload;
                self.reply_pos = 0;
                if let Ok(parsed) =
                    PredictionUpdate::read_frame(&mut self.reply.as_slice(), MAX_BYTES)
                {
                    self.served = Some(ServedPrediction {
                        kind: update_kind(&parsed.update),
                        state_tick: parsed.state_tick,
                        applied: (parsed.applied_sequence, parsed.applied_tick),
                    });
                }
                let count = buffer.len().min(self.reply.len());
                buffer[..count].copy_from_slice(&self.reply[..count]);
                self.reply_pos = count;
                return Ok(count);
            }
            if self.network.now >= self.deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "prediction fault stream timed out",
                ));
            }
            self.network.advance();
        }
    }
}

fn prediction_reply_frame(
    state_tick: u64,
    applied: (u64, u64),
    update: SnapshotUpdate<'_>,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    PredictionUpdate {
        applied_sequence: applied.0,
        applied_tick: applied.1,
        state_tick,
        update,
    }
    .write_frame(&mut bytes, MAX_BYTES)
    .expect("encode prediction frame");
    assert!(bytes.starts_with(&PredictionUpdate::HEADER));
    bytes
}

fn run_prediction_attempt(
    network: &mut FaultNetwork,
    server: &mut SimServer,
    client: &mut PredictionClient,
    registry: &ComponentRegistry,
) -> (Result<(), SceneDeltaStreamError>, Option<ServedPrediction>) {
    let mut stream = PredictionFaultStream::new(network, server, 6);
    let result = client
        .synchronize(&mut stream, registry, 8, MAX_BYTES)
        .map(|_| ());
    let served = stream.served.clone();
    drop(stream);
    (result, served)
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one deterministic run covers prediction/ack convergence through loss, duplication, reordering and timeouts, old reply/stale ack rejection and final scene reconciliation"
)]
fn prediction_client_reconciles_ack_and_state_under_faults() {
    let final_tick = 8_u64;
    let mut server = SimServer::new(8, MAX_BYTES, None, None);
    server.publish(scene_snapshot(0, 1));
    let mut client = PredictionClient::default();
    let registry = ComponentRegistry::default();
    let mut network = FaultNetwork::new(
        FaultProfile::lossy(QUALIFICATION_SEED ^ 0x1606),
        FaultProfile::lossy(QUALIFICATION_SEED ^ 0x1707),
    );
    let mut attempts = 0_usize;
    let mut confirmed_tick = 0_u64;
    let mut accepted_ticks = Vec::new();
    let mut accepted_acks: Vec<(u64, u64)> = Vec::new();
    let mut rejected = 0_usize;
    let mut timeouts = 0_usize;
    let mut semantic_rejections = 0_usize;
    let mut accepted_frames = Vec::new();

    while !(confirmed_tick == final_tick && client.applied_input() == (2, final_tick)) {
        assert!(
            attempts < 80,
            "prediction client did not converge in {} attempts: confirmed_tick={confirmed_tick}, ack={:?}, server={:?}, links=({}, {}), rejected={rejected}",
            attempts,
            client.applied_input(),
            (server.latest().tick, server.latest().state_crc32c),
            network.c2s.pending(),
            network.s2c.pending()
        );
        let desired_tick = (1 + (attempts as u64) / 2).min(final_tick);
        while server.latest().tick < desired_tick {
            let tick = server.latest().tick + 1;
            server.publish(scene_snapshot(0, tick));
            match tick {
                4 => server.set_applied(1, 4),
                8 => server.set_applied(2, 8),
                _ => {}
            }
        }
        let ack_before = client.applied_input();
        let (result, served) =
            run_prediction_attempt(&mut network, &mut server, &mut client, &registry);
        match result {
            Ok(()) => {
                let served = served.expect("accepted prediction reply must have been served");
                assert!(
                    served.state_tick >= confirmed_tick,
                    "accepted state tick regressed from {confirmed_tick} to {}",
                    served.state_tick
                );
                assert_eq!(
                    served.applied,
                    client.applied_input(),
                    "served acknowledgement must match client applied state"
                );
                confirmed_tick = served.state_tick;
                accepted_ticks.push(served.state_tick);
                let ack = client.applied_input();
                if let Some(&previous) = accepted_acks.last() {
                    assert!(
                        (ack.0 == previous.0 && ack.1 == previous.1)
                            || (ack.0 > previous.0 && ack.1 > previous.1),
                        "acknowledgement regressed from {previous:?} to {ack:?}"
                    );
                }
                accepted_acks.push(ack);
                accepted_frames.push(served);
            }
            Err(error) => {
                rejected += 1;
                if served.is_some() {
                    semantic_rejections += 1;
                } else {
                    timeouts += 1;
                }
                assert_eq!(
                    client.applied_input(),
                    ack_before,
                    "failed prediction synchronize must preserve applied ack ({error})"
                );
            }
        }
        attempts += 1;
    }
    assert!(attempts < 80);
    assert_eq!(server.latest().tick, final_tick);
    assert_eq!(client.applied_input(), (2, final_tick));
    assert!(
        accepted_ticks.windows(2).all(|pair| pair[0] <= pair[1]),
        "accepted state ticks must be monotonic: {accepted_ticks:?}"
    );
    assert_eq!(accepted_ticks.last(), Some(&final_tick));
    assert_eq!(accepted_acks.last(), Some(&(2, final_tick)));
    assert!(rejected > 0, "lossy/timeout run must reject some attempts");
    assert_eq!(timeouts + semantic_rejections, rejected);
    assert!(
        timeouts > 0,
        "fixed seed must exercise at least one lost/delayed-reply timeout: {timeouts} timeouts, {semantic_rejections} semantic rejects"
    );
    assert!(
        accepted_frames
            .iter()
            .any(|frame| frame.kind == SnapshotKind::Full),
        "prediction run must include a full baseline"
    );
    assert!(
        accepted_frames
            .iter()
            .any(|frame| frame.kind == SnapshotKind::Delta),
        "prediction run must include an authoritative delta"
    );
    let (c2s, s2c) = network.stats();
    assert!(
        c2s.lost > 0 || s2c.lost > 0,
        "fixed seed must exercise loss: {c2s:?} {s2c:?}"
    );
    assert!(
        c2s.duplicated > 0 || s2c.duplicated > 0,
        "fixed seed must exercise duplication: {c2s:?} {s2c:?}"
    );
    assert!(
        c2s.reordered > 0 || s2c.reordered > 0,
        "fixed seed must exercise reordering: {c2s:?} {s2c:?}"
    );
    assert!(c2s.max_depth <= 4 && s2c.max_depth <= 4);

    // Final scene matches authoritative tick 8: translations and removal (beacon).
    let expected = scene_snapshot(0, final_tick);
    let scene = client
        .replay_pending(&registry, 8, &[], 0, |_, ()| Ok(()))
        .expect("replay confirmed authoritative scene");
    for object in &expected.document.objects {
        let node = scene
            .resolve(&object.id)
            .unwrap_or_else(|| panic!("missing authoritative object {:?}", object.id.0));
        let local = scene.graph.local(node).expect("local transform");
        assert_eq!(
            local.translation.to_array(),
            object.translation,
            "authoritative translation mismatch for {:?}",
            object.id.0
        );
    }
    assert!(
        scene.resolve(&ObjectId("beacon".into())).is_none(),
        "beacon should have been removed by the authoritative delta stream"
    );

    // Old reply arriving after convergence is rejected as stale and leaves state intact.
    let old_frame = prediction_reply_frame(
        1,
        (0, 0),
        SnapshotUpdate::Full(Cow::Borrowed(&scene_snapshot(0, 1))),
    );
    let mut inject = FaultNetwork::new(
        FaultProfile::scripted(QUALIFICATION_SEED ^ 0x1808, 8),
        FaultProfile::scripted(QUALIFICATION_SEED ^ 0x1909, 8),
    );
    inject.send_reply_with_latency(old_frame, 0);
    let ack_before = client.applied_input();
    let (result, served) = run_prediction_attempt(&mut inject, &mut server, &mut client, &registry);
    let error = result.expect_err("old prediction reply must be rejected");
    assert!(
        error.to_string().contains("stale prediction reply"),
        "unexpected old prediction error: {error}"
    );
    assert_eq!(served.map(|frame| frame.state_tick), Some(1));
    assert_eq!(client.applied_input(), ack_before);
    let scene = client
        .replay_pending(&registry, 8, &[], 0, |_, ()| Ok(()))
        .expect("state preserved after stale reply");
    assert!(scene.resolve(&ObjectId("beacon".into())).is_none());

    // A stale acknowledgement on a current-state reply is rejected before state/ack update.
    let stale_ack_frame = prediction_reply_frame(final_tick, (0, 0), SnapshotUpdate::UpToDate);
    let mut inject = FaultNetwork::new(
        FaultProfile::scripted(QUALIFICATION_SEED ^ 0x1A0A, 8),
        FaultProfile::scripted(QUALIFICATION_SEED ^ 0x1B0B, 8),
    );
    inject.send_reply_with_latency(stale_ack_frame, 0);
    let (result, served) = run_prediction_attempt(&mut inject, &mut server, &mut client, &registry);
    let error = result.expect_err("stale acknowledgement must be rejected");
    assert!(
        error.to_string().contains("stale prediction reply"),
        "unexpected stale ack error: {error}"
    );
    assert_eq!(served.map(|frame| frame.applied), Some((0, 0)));
    assert_eq!(client.applied_input(), (2, final_tick));

    // A clean follow-up attempt accepts the authoritative UpToDate reply.
    let mut clean = FaultNetwork::new(
        FaultProfile::scripted(QUALIFICATION_SEED ^ 0x1C0C, 8),
        FaultProfile::scripted(QUALIFICATION_SEED ^ 0x1D0D, 8),
    );
    let (result, served) = run_prediction_attempt(&mut clean, &mut server, &mut client, &registry);
    assert!(
        result.is_ok(),
        "clean follow-up should accept authoritative up-to-date: {result:?}"
    );
    assert_eq!(client.applied_input(), (2, final_tick));
    assert!(served.is_some(), "clean follow-up must have served a reply");
    assert_eq!(confirmed_tick, final_tick);
}
