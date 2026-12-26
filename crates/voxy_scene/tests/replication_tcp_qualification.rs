//! Real loopback TCP qualification for authoritative replication.
//!
//! The frame-level harness in `replication_qualification.rs` covers protocol
//! logic against a logical fault network. This suite closes the transport
//! residual: every scenario below runs the real `ReplicationServer`/client
//! framing over loopback `TcpListener`/`TcpStream` sockets through a
//! deterministic, seedable fault proxy that applies real latency, packet loss,
//! duplication, pair reordering and bounded delivery queues.
//!
//! | Test | Transport/faults | Coverage |
//! | --- | --- | --- |
//! | [`unkeyed_snapshot_faults_over_real_tcp`] | lossy/duplicating/stalling proxy | full/delta/up-to-date, retry/reconnect, stalled-timeout retry, evicted-baseline full resync, final state equality |
//! | [`keyed_snapshot_faults_and_injections_over_real_tcp`] | lossy/duplicating proxy + clean injection proxy | keyed snapshot full/delta/up-to-date/resync, persistent watermark, server nonce rollover, replay/tamper/wrong-key/wrong-nonce/divergent/duplicate rejection, reconnect |
//! | [`keyed_prediction_faults_and_reconnect_over_real_tcp`] | lossy/duplicating proxy + clean injection proxy | `AuthenticatedPredictionClient` full/delta/up-to-date/resync, ack monotonicity, replay/tamper/wrong-key/wrong-nonce/stale-ack/divergent/duplicate rejection, `synchronize_authenticated`, reconnect |
//! | [`keyed_character_checkpoint_and_reorder_over_real_tcp`] | lossy/duplicating proxy + pair-reorder proxy + clean injection proxy | character/checkpoint records, shared persistent watermark, drops/duplicates, reordered signed frames, replay/tamper/wrong-key/wrong-nonce rejection, reconnect |
//! | [`tcp_proxy_reordered_and_bounded_queue_semantics`] | pair-reorder and collect-queue proxies | signed snapshot/prediction reply swap, bounded reply queue overflow/drop and follow-up convergence, clean shutdown |
//!
//! Fault decisions are seeded with fixed SplitMix64 streams and latency is
//! real wall-clock time (small millisecond budgets). Real loopback scheduling
//! can vary exact retry counts, so assertions check invariants and bounds
//! rather than a fixed number of retries.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use voxy_scene::{
    AUTHENTICATED_HEADER, AUTHENTICATED_PREDICTION_HEADER, AuthenticatedPredictionClient,
    AuthenticatedPredictionReply, AuthenticatedRecordKind, AuthenticatedReply, ComponentRegistry,
    NonceWatermark, ObjectId, PersistentWatermark, PredictionUpdate, ReplicationClient,
    ReplicationKey, ReplicationServer, SceneDocument, SceneObject, ServerNonceCounter,
    SnapshotBaseline, SnapshotUpdate, TickSnapshot, owned_full, read_authenticated_record,
    write_authenticated_record,
};

const MAX_BYTES: usize = 256 * 1024;
/// Reply wait of one attempt that the caller retries, so a lost reply stays cheap.
const CLIENT_TIMEOUT: Duration = Duration::from_millis(150);
/// Reply wait of an exchange without a retry. The reply always comes, and a
/// loaded machine may take longer than one retried attempt to schedule the
/// proxy and server threads and to sync the nonce file.
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const DRAIN_TIMEOUT: Duration = Duration::from_millis(15);
const MAX_ATTEMPTS: usize = 160;

/// Fixed-size request headers used only for the character/checkpoint/crafted
/// record exchanges in this transport harness; replies always use the real
/// `VXSR` authenticated record family headers.
const REQUEST_CHARACTER: [u8; 5] = *b"VXRC\x01";
const REQUEST_CHECKPOINT: [u8; 5] = *b"VXCK\x01";
const REQUEST_CRAFTED: [u8; 5] = *b"VXCX\x01";
/// Bounded client-to-server request queue capacity; reply queue capacity is
/// configured per proxy via [`FaultConfig::max_queue`].
const REQUEST_QUEUE_CAPACITY: usize = 32;

// ---------------------------------------------------------------------------
// Deterministic PRNG, scene fixtures and temp directories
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

    fn chance(&mut self, permille: u32) -> bool {
        permille > 0 && self.next_u64() % 1000 < u64::from(permille)
    }

    fn range_inclusive(&mut self, minimum: u64, maximum: u64) -> u64 {
        assert!(minimum <= maximum);
        minimum + self.next_u64() % (maximum - minimum + 1)
    }
}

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
            "voxy-replication-tcp-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("create tcp qualification temp dir");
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

fn persistent_last(path: &Path, key: &ReplicationKey) -> Option<u64> {
    PersistentWatermark::load(path, key)
        .expect("load persistent watermark")
        .last()
}

fn assert_tick_not_regressed(before: Option<u64>, after: Option<u64>, context: &str) {
    if let Some(before) = before {
        assert!(
            after.is_some_and(|after| after >= before),
            "{context}: confirmed tick regressed from {before} to {after:?}"
        );
    }
}

fn assert_server_nonce_block_covers(nonce_path: &Path, key: &ReplicationKey, last_nonce: u64) {
    let block = ServerNonceCounter::read_reserved_block(nonce_path, key)
        .expect("read reserved server nonce block")
        .expect("server nonce block exists");
    assert!(
        block.base <= last_nonce && last_nonce < block.end,
        "reserved server nonce block {block:?} must cover last generated nonce {last_nonce}"
    );
}

// ---------------------------------------------------------------------------
// Raw wire framing parsing shared by the proxy and test clients
// ---------------------------------------------------------------------------

fn authenticated_prefix_len(kind: AuthenticatedRecordKind) -> usize {
    kind.prefix_len()
}

fn parse_authenticated_kind(byte: u8) -> Option<AuthenticatedRecordKind> {
    match byte {
        1 => Some(AuthenticatedRecordKind::Snapshot),
        2 => Some(AuthenticatedRecordKind::Prediction),
        3 => Some(AuthenticatedRecordKind::Character),
        4 => Some(AuthenticatedRecordKind::Checkpoint),
        5 => Some(AuthenticatedRecordKind::InputAck),
        6 => Some(AuthenticatedRecordKind::AppliedInput),
        7 => Some(AuthenticatedRecordKind::UnsequencedInputAck),
        _ => None,
    }
}

/// Length of the next client request frame in `buffer`, if complete.
fn request_frame_len(buffer: &[u8]) -> Result<Option<usize>, String> {
    if buffer.len() < 5 {
        return Ok(None);
    }
    let header = &buffer[..5];
    let total = if header == b"VXSB\x01" {
        18
    } else if header == b"VXSP\x02" {
        23
    } else if header == REQUEST_CHARACTER
        || header == REQUEST_CHECKPOINT
        || header == REQUEST_CRAFTED
    {
        5
    } else {
        return Err(format!("unknown client request header {header:?}"));
    };
    Ok((buffer.len() >= total).then_some(total))
}

/// Length of the next server reply frame in `buffer`, if complete. Handles the
/// unkeyed length-prefixed update frames and every authenticated record family.
fn reply_frame_len(buffer: &[u8]) -> Result<Option<usize>, String> {
    if buffer.len() < 5 {
        return Ok(None);
    }
    if &buffer[..4] == b"VXSR" {
        let kind = parse_authenticated_kind(buffer[4])
            .ok_or_else(|| format!("unknown authenticated reply kind {}", buffer[4]))?;
        let overhead = 5 + authenticated_prefix_len(kind) + 8 + 32 + 4;
        if buffer.len() < overhead {
            return Ok(None);
        }
        let length_at = overhead - 4;
        let payload_len = u32::from_be_bytes(
            buffer[length_at..overhead]
                .try_into()
                .expect("payload length"),
        ) as usize;
        if payload_len > MAX_BYTES {
            return Err("oversized authenticated reply frame".into());
        }
        let total = overhead + payload_len;
        Ok((buffer.len() >= total).then_some(total))
    } else {
        let payload_len =
            u32::from_be_bytes(buffer[..4].try_into().expect("reply length")) as usize;
        if payload_len > MAX_BYTES {
            return Err("oversized unkeyed reply frame".into());
        }
        let total = 4 + payload_len;
        Ok((buffer.len() >= total).then_some(total))
    }
}

fn connect_stream(address: SocketAddr, read_timeout: Duration) -> io::Result<TcpStream> {
    let stream = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(read_timeout))?;
    stream.set_write_timeout(Some(CONNECT_TIMEOUT))?;
    Ok(stream)
}

/// Reads one complete reply frame from a blocking client stream.
fn read_raw_reply_frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 5];
    stream.read_exact(&mut header)?;
    if &header[..4] == b"VXSR" {
        let kind = parse_authenticated_kind(header[4])
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "unknown auth kind"))?;
        let prefix_len = authenticated_prefix_len(kind);
        let mut rest = vec![0u8; prefix_len + 8 + 32 + 4];
        stream.read_exact(&mut rest)?;
        let length_at = rest.len() - 4;
        let payload_len = u32::from_be_bytes([
            rest[length_at],
            rest[length_at + 1],
            rest[length_at + 2],
            rest[length_at + 3],
        ]) as usize;
        if payload_len > MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "oversized reply",
            ));
        }
        let mut frame = Vec::with_capacity(5 + rest.len() + payload_len);
        frame.extend_from_slice(&header);
        frame.extend_from_slice(&rest);
        let payload_start = frame.len();
        frame.resize(payload_start + payload_len, 0);
        stream.read_exact(&mut frame[payload_start..])?;
        Ok(frame)
    } else {
        let payload_len = u32::from_be_bytes(header[..4].try_into().expect("u32")) as usize;
        if payload_len == 0 || payload_len > MAX_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid reply length",
            ));
        }
        let mut frame = Vec::with_capacity(4 + payload_len);
        frame.extend_from_slice(&header[..4]);
        frame.push(header[4]);
        let remaining = payload_len - 1;
        let start = frame.len();
        frame.resize(start + remaining, 0);
        stream.read_exact(&mut frame[start..])?;
        Ok(frame)
    }
}

/// Reads reply frames until the stream closes, times out, or fails. The first
/// frame uses `initial`; subsequent reads (draining duplicates) use `drain`.
fn read_frames_until_drain(
    stream: &mut TcpStream,
    initial: Duration,
    drain: Duration,
) -> (Vec<Vec<u8>>, Option<String>) {
    let _ = stream.set_read_timeout(Some(initial));
    let mut frames = Vec::new();
    loop {
        match read_raw_reply_frame(stream) {
            Ok(frame) => {
                frames.push(frame);
                let _ = stream.set_read_timeout(Some(drain));
            }
            Err(error) => return (frames, Some(format!("{:?}: {error}", error.kind()))),
        }
    }
}

/// Writes a client request frame and flushes it.
fn write_request_frame(stream: &mut TcpStream, frame: &[u8]) -> io::Result<()> {
    stream.write_all(frame)?;
    stream.flush()
}

// ---------------------------------------------------------------------------
// Deterministic fault-injecting TCP proxy
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct FaultConfig {
    seed: u64,
    request_loss_permille: u32,
    reply_loss_permille: u32,
    request_duplicate_permille: u32,
    reply_duplicate_permille: u32,
    reorder_reply_permille: u32,
    latency_min_ms: u64,
    latency_max_ms: u64,
    duplicate_delay_ms: u64,
    max_queue: usize,
    collect_once_ms: Option<u64>,
    stall_first_reply_ms: Option<u64>,
    reorder_hold_timeout_ms: u64,
}

impl FaultConfig {
    fn clean(seed: u64) -> Self {
        Self {
            seed,
            request_loss_permille: 0,
            reply_loss_permille: 0,
            request_duplicate_permille: 0,
            reply_duplicate_permille: 0,
            reorder_reply_permille: 0,
            latency_min_ms: 0,
            latency_max_ms: 0,
            duplicate_delay_ms: 0,
            max_queue: 16,
            collect_once_ms: None,
            stall_first_reply_ms: None,
            reorder_hold_timeout_ms: 80,
        }
    }

    fn lossy(seed: u64) -> Self {
        Self {
            seed,
            request_loss_permille: 400,
            reply_loss_permille: 400,
            request_duplicate_permille: 200,
            reply_duplicate_permille: 800,
            reorder_reply_permille: 0,
            latency_min_ms: 1,
            latency_max_ms: 3,
            duplicate_delay_ms: 4,
            max_queue: 8,
            collect_once_ms: None,
            stall_first_reply_ms: Some(300),
            reorder_hold_timeout_ms: 80,
        }
    }

    fn reorder(seed: u64) -> Self {
        Self {
            reorder_reply_permille: 1000,
            latency_min_ms: 1,
            latency_max_ms: 1,
            ..Self::clean(seed)
        }
    }

    fn collect_queue(seed: u64) -> Self {
        Self {
            collect_once_ms: Some(100),
            latency_min_ms: 1,
            latency_max_ms: 1,
            max_queue: 2,
            ..Self::clean(seed)
        }
    }
}

#[derive(Clone, Debug, Default)]
struct ProxyStats {
    accepted_connections: u64,
    active_connections: u64,
    requests_seen: u64,
    replies_seen: u64,
    requests_delivered: u64,
    replies_delivered: u64,
    lost_requests: u64,
    lost_replies: u64,
    duplicated_requests: u64,
    duplicated_replies: u64,
    reordered_replies: u64,
    queue_drops_requests: u64,
    queue_drops_replies: u64,
    max_queue_depth: usize,
    max_reply_depth: usize,
    max_planned_latency_ms: u64,
    stalls: u64,
    collects: u64,
    protocol_errors: u64,
}

struct ProxyInner {
    config: FaultConfig,
    server_addr: SocketAddr,
    shutdown: AtomicBool,
    stats: Mutex<ProxyStats>,
    rng: Mutex<Rng>,
    next_frame_id: AtomicU64,
    next_connection_id: AtomicU64,
    collect_used: AtomicBool,
    stall_used: AtomicBool,
}

impl ProxyInner {
    fn roll(&self, permille: u32) -> bool {
        self.rng.lock().expect("proxy rng lock").chance(permille)
    }

    fn planned_latency_ms(&self) -> u64 {
        let mut rng = self.rng.lock().expect("proxy rng lock");
        rng.range_inclusive(self.config.latency_min_ms, self.config.latency_max_ms)
    }

    fn record_latency(&self, latency_ms: u64) {
        let mut stats = self.stats.lock().expect("proxy stats lock");
        stats.max_planned_latency_ms = stats.max_planned_latency_ms.max(latency_ms);
    }

    fn stat(&self, update: impl FnOnce(&mut ProxyStats)) {
        let mut stats = self.stats.lock().expect("proxy stats lock");
        update(&mut stats);
    }

    fn snapshot(&self) -> ProxyStats {
        self.stats.lock().expect("proxy stats lock").clone()
    }
}

struct FaultProxy {
    addr: SocketAddr,
    inner: Arc<ProxyInner>,
    accept_handle: Option<JoinHandle<()>>,
    handlers: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

impl FaultProxy {
    fn start(server_addr: SocketAddr, config: FaultConfig) -> Self {
        assert!(config.max_queue > 0, "bounded proxy queue needs capacity");
        assert!(
            config.latency_min_ms <= config.latency_max_ms,
            "latency range must be ordered"
        );
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind tcp fault proxy");
        listener
            .set_nonblocking(true)
            .expect("proxy listener nonblocking");
        let addr = listener.local_addr().expect("proxy local addr");
        let inner = Arc::new(ProxyInner {
            config,
            server_addr,
            shutdown: AtomicBool::new(false),
            stats: Mutex::new(ProxyStats::default()),
            rng: Mutex::new(Rng::new(0)),
            next_frame_id: AtomicU64::new(1),
            next_connection_id: AtomicU64::new(1),
            collect_used: AtomicBool::new(false),
            stall_used: AtomicBool::new(false),
        });
        // The proxy RNG is seeded once; handlers draw from it in frame order.
        let seed = inner.config.seed;
        *inner.rng.lock().expect("proxy rng init") = Rng::new(seed);
        let handlers: Arc<Mutex<Vec<JoinHandle<()>>>> = Arc::new(Mutex::new(Vec::new()));
        let accept_inner = Arc::clone(&inner);
        let accept_handlers = Arc::clone(&handlers);
        let accept_handle = thread::Builder::new()
            .name("voxy-test-tcp-proxy".into())
            .spawn(move || proxy_accept_loop(listener, accept_inner, accept_handlers))
            .expect("spawn proxy accept thread");
        Self {
            addr,
            inner,
            accept_handle: Some(accept_handle),
            handlers,
        }
    }

    fn addr(&self) -> SocketAddr {
        self.addr
    }

    fn shutdown(&mut self) -> ProxyStats {
        self.inner.shutdown.store(true, Ordering::Release);
        if let Some(handle) = self.accept_handle.take() {
            handle.join().expect("proxy accept thread joined");
        }
        let mut handlers = self.handlers.lock().expect("proxy handlers lock");
        for handle in handlers.drain(..) {
            handle.join().expect("proxy connection thread joined");
        }
        drop(handlers);
        self.inner.snapshot()
    }
}

impl Drop for FaultProxy {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

fn proxy_accept_loop(
    listener: TcpListener,
    inner: Arc<ProxyInner>,
    handlers: Arc<Mutex<Vec<JoinHandle<()>>>>,
) {
    loop {
        if inner.shutdown.load(Ordering::Acquire) {
            break;
        }
        match listener.accept() {
            Ok((client, _)) => {
                let connection_id = inner.next_connection_id.fetch_add(1, Ordering::Relaxed);
                let conn_inner = Arc::clone(&inner);
                let handle = thread::Builder::new()
                    .name(format!("voxy-test-tcp-proxy-conn-{connection_id}"))
                    .spawn(move || {
                        conn_inner.stat(|stats| {
                            stats.accepted_connections += 1;
                            stats.active_connections += 1;
                        });
                        if let Err(error) = ProxyConn::new(client, conn_inner.clone()).run() {
                            conn_inner.stat(|stats| {
                                stats.protocol_errors += 1;
                            });
                            let _ = error;
                        }
                        conn_inner.stat(|stats| {
                            stats.active_connections = stats.active_connections.saturating_sub(1);
                        });
                    });
                match handle {
                    Ok(handle) => handlers.lock().expect("proxy handlers lock").push(handle),
                    Err(_) => {
                        inner.stat(|stats| stats.protocol_errors += 1);
                    }
                }
                handlers
                    .lock()
                    .expect("proxy handlers lock")
                    .retain(|handle| !handle.is_finished());
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(1));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    let _ = listener.set_nonblocking(true);
}

struct ScheduledFrame {
    id: u64,
    bytes: Vec<u8>,
    offset: usize,
    deliver_at: Instant,
}

struct ProxyConn {
    inner: Arc<ProxyInner>,
    client: TcpStream,
    server: TcpStream,
    client_in: Vec<u8>,
    server_in: Vec<u8>,
    to_server: VecDeque<ScheduledFrame>,
    to_client: VecDeque<ScheduledFrame>,
    held_reply: Option<(Vec<u8>, bool)>,
    held_at: Instant,
    hold_replies_until: Option<Instant>,
    client_eof: bool,
    server_eof: bool,
    abort: bool,
    graceful: bool,
}

impl ProxyConn {
    fn new(client: TcpStream, inner: Arc<ProxyInner>) -> Self {
        let server = connect_stream(inner.server_addr, CONNECT_TIMEOUT).expect("proxy backend");
        client.set_nonblocking(true).expect("client nonblocking");
        server.set_nonblocking(true).expect("server nonblocking");
        Self {
            inner,
            client,
            server,
            client_in: Vec::new(),
            server_in: Vec::new(),
            to_server: VecDeque::new(),
            to_client: VecDeque::new(),
            held_reply: None,
            held_at: Instant::now(),
            hold_replies_until: None,
            client_eof: false,
            server_eof: false,
            abort: false,
            graceful: false,
        }
    }

    fn run(mut self) -> io::Result<()> {
        loop {
            if self.abort || self.inner.shutdown.load(Ordering::Acquire) {
                break;
            }
            let now = Instant::now();
            self.release_expired(now);
            self.poll_client()?;
            if self.abort {
                break;
            }
            self.poll_server()?;
            if self.abort {
                break;
            }
            self.drain_queues(now)?;
            if self.abort {
                break;
            }
            if self.server_eof && self.to_client.is_empty() && self.held_reply.is_none() {
                self.graceful = true;
                break;
            }
            if self.client_eof {
                break;
            }
            thread::sleep(Duration::from_millis(1));
        }
        if self.graceful {
            let _ = self.client.shutdown(std::net::Shutdown::Write);
        } else {
            let _ = self.client.shutdown(std::net::Shutdown::Both);
        }
        let _ = self.server.shutdown(std::net::Shutdown::Both);
        Ok(())
    }

    fn release_expired(&mut self, now: Instant) {
        if let Some((bytes, duplicate)) = self.held_reply.take() {
            let timeout = self.inner.config.reorder_hold_timeout_ms;
            if now.duration_since(self.held_at) >= Duration::from_millis(timeout) {
                let latency = self.inner.planned_latency_ms();
                self.enqueue_reply(bytes, duplicate, latency, now);
            } else {
                self.held_reply = Some((bytes, duplicate));
            }
        }
    }

    fn poll_client(&mut self) -> io::Result<()> {
        if self.client_eof {
            return Ok(());
        }
        let mut buffer = [0u8; 4096];
        loop {
            match self.client.read(&mut buffer) {
                Ok(0) => {
                    self.client_eof = true;
                    self.abort = true;
                    return Ok(());
                }
                Ok(n) => self.client_in.extend_from_slice(&buffer[..n]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => {
                    self.client_eof = true;
                    self.abort = true;
                    return Ok(());
                }
            }
        }
        loop {
            match request_frame_len(&self.client_in) {
                Ok(Some(len)) => {
                    let frame = self.client_in.drain(..len).collect::<Vec<_>>();
                    self.handle_request(frame);
                    if self.abort {
                        return Ok(());
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    self.inner.stat(|stats| stats.protocol_errors += 1);
                    self.abort = true;
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    fn handle_request(&mut self, frame: Vec<u8>) {
        let config = self.inner.config.clone();
        self.inner.stat(|stats| stats.requests_seen += 1);
        if self.inner.roll(config.request_loss_permille) {
            self.inner.stat(|stats| stats.lost_requests += 1);
            self.abort = true;
            return;
        }
        let duplicate = self.inner.roll(config.request_duplicate_permille);
        let latency = self.inner.planned_latency_ms();
        self.inner.record_latency(latency);
        let now = Instant::now();
        if !self.enqueue_request(frame.clone(), latency, now) {
            self.abort = true;
            return;
        }
        if duplicate {
            self.inner.stat(|stats| stats.duplicated_requests += 1);
            if !self.enqueue_request(frame, latency + 1, now) {
                self.abort = true;
            }
        }
    }

    fn poll_server(&mut self) -> io::Result<()> {
        if self.server_eof {
            return Ok(());
        }
        let mut buffer = [0u8; 4096];
        let mut eof = false;
        loop {
            match self.server.read(&mut buffer) {
                Ok(0) => {
                    eof = true;
                    break;
                }
                Ok(n) => self.server_in.extend_from_slice(&buffer[..n]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => {
                    eof = true;
                    break;
                }
            }
        }
        if eof {
            self.server_eof = true;
        }
        loop {
            match reply_frame_len(&self.server_in) {
                Ok(Some(len)) => {
                    let frame = self.server_in.drain(..len).collect::<Vec<_>>();
                    self.handle_reply(frame);
                    if self.abort {
                        return Ok(());
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    self.inner.stat(|stats| stats.protocol_errors += 1);
                    self.abort = true;
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    fn handle_reply(&mut self, frame: Vec<u8>) {
        let config = self.inner.config.clone();
        self.inner.stat(|stats| stats.replies_seen += 1);
        let now = Instant::now();
        if let Some(stall_ms) = config.stall_first_reply_ms
            && !self.inner.stall_used.swap(true, Ordering::AcqRel)
        {
            self.inner.stat(|stats| stats.stalls += 1);
            self.inner.record_latency(stall_ms);
            self.enqueue_reply(frame, false, stall_ms, now);
            return;
        }
        if config.collect_once_ms.is_some() && !self.inner.collect_used.swap(true, Ordering::AcqRel)
        {
            self.inner.stat(|stats| stats.collects += 1);
            self.hold_replies_until = config
                .collect_once_ms
                .map(|ms| now + Duration::from_millis(ms));
        }
        if self.inner.roll(config.reply_loss_permille) {
            self.inner.stat(|stats| stats.lost_replies += 1);
            self.abort = true;
            return;
        }
        let duplicate = self.inner.roll(config.reply_duplicate_permille);
        let latency = self.inner.planned_latency_ms();
        self.inner.record_latency(latency);
        let reorder =
            config.reorder_reply_permille > 0 && self.inner.roll(config.reorder_reply_permille);
        if let Some((held, held_duplicate)) = self.held_reply.take() {
            // A second reply arrived while the first was held: deliver the
            // newer reply first, then the held older reply (deterministic swap).
            self.enqueue_reply(frame, duplicate, latency, now);
            self.inner.record_latency(latency);
            self.enqueue_reply(held, held_duplicate, latency + 1, now);
            self.inner.stat(|stats| stats.reordered_replies += 1);
            return;
        }
        if reorder {
            self.held_reply = Some((frame, duplicate));
            self.held_at = now;
            return;
        }
        self.enqueue_reply(frame, duplicate, latency, now);
    }

    fn enqueue_request(&mut self, bytes: Vec<u8>, latency_ms: u64, now: Instant) -> bool {
        let id = self.inner.next_frame_id.fetch_add(1, Ordering::Relaxed);
        let deliver_at = now + Duration::from_millis(latency_ms);
        if self.to_server.len() >= REQUEST_QUEUE_CAPACITY {
            self.inner.stat(|stats| stats.queue_drops_requests += 1);
            return false;
        }
        let position = self
            .to_server
            .iter()
            .position(|pending| (pending.deliver_at, pending.id) > (deliver_at, id))
            .unwrap_or(self.to_server.len());
        self.to_server.insert(
            position,
            ScheduledFrame {
                id,
                bytes,
                offset: 0,
                deliver_at,
            },
        );
        let depth = self.to_server.len();
        self.inner
            .stat(|stats| stats.max_queue_depth = stats.max_queue_depth.max(depth));
        true
    }

    fn enqueue_reply(&mut self, bytes: Vec<u8>, duplicate: bool, latency_ms: u64, now: Instant) {
        if duplicate {
            let copy = bytes.clone();
            self.enqueue_reply_copy(bytes, latency_ms, now);
            self.inner.stat(|stats| stats.duplicated_replies += 1);
            let extra = self.inner.config.duplicate_delay_ms;
            self.enqueue_reply_copy(copy, latency_ms + extra, now);
        } else {
            self.enqueue_reply_copy(bytes, latency_ms, now);
        }
    }

    fn enqueue_reply_copy(&mut self, bytes: Vec<u8>, latency_ms: u64, now: Instant) {
        let max_queue = self.inner.config.max_queue;
        if self.to_client.len() >= max_queue {
            self.inner.stat(|stats| stats.queue_drops_replies += 1);
            return;
        }
        let id = self.inner.next_frame_id.fetch_add(1, Ordering::Relaxed);
        let deliver_at = now + Duration::from_millis(latency_ms);
        let position = self
            .to_client
            .iter()
            .position(|pending| (pending.deliver_at, pending.id) > (deliver_at, id))
            .unwrap_or(self.to_client.len());
        self.to_client.insert(
            position,
            ScheduledFrame {
                id,
                bytes,
                offset: 0,
                deliver_at,
            },
        );
        let depth = self.to_client.len();
        self.inner.stat(|stats| {
            stats.max_queue_depth = stats.max_queue_depth.max(depth);
            stats.max_reply_depth = stats.max_reply_depth.max(depth);
        });
    }

    fn drain_queues(&mut self, now: Instant) -> io::Result<()> {
        let hold_replies = self.hold_replies_until.is_some_and(|until| now < until);
        if self.hold_replies_until.is_some() && !hold_replies {
            self.hold_replies_until = None;
        }
        let request_result = drain_scheduled(
            &mut self.server,
            &mut self.to_server,
            now,
            &self.inner,
            true,
        );
        if !request_result {
            self.abort = true;
            return Ok(());
        }
        if !hold_replies {
            let reply_result = drain_scheduled(
                &mut self.client,
                &mut self.to_client,
                now,
                &self.inner,
                false,
            );
            if !reply_result {
                self.abort = true;
            }
        }
        Ok(())
    }
}

/// Drains due scheduled frames into `destination`. Returns `false` on a socket
/// write failure so the handler can abort.
fn drain_scheduled(
    destination: &mut TcpStream,
    queue: &mut VecDeque<ScheduledFrame>,
    now: Instant,
    inner: &ProxyInner,
    requests: bool,
) -> bool {
    while let Some(front) = queue.front_mut() {
        if front.deliver_at > now {
            break;
        }
        loop {
            match destination.write(&front.bytes[front.offset..]) {
                Ok(0) => return false,
                Ok(written) => {
                    front.offset += written;
                    if front.offset == front.bytes.len() {
                        queue.pop_front();
                        inner.stat(|stats| {
                            if requests {
                                stats.requests_delivered += 1;
                            } else {
                                stats.replies_delivered += 1;
                            }
                        });
                        break;
                    }
                }
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock
                        || error.kind() == io::ErrorKind::Interrupted =>
                {
                    return true;
                }
                Err(_) => return false,
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Loopback qualification server using the real replication framing
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ServerConfig {
    history: usize,
    key: Option<ReplicationKey>,
    nonce_path: Option<PathBuf>,
    nonce_seed: u64,
    nonce_block: u64,
}

impl ServerConfig {
    fn unkeyed(history: usize) -> Self {
        Self {
            history,
            key: None,
            nonce_path: None,
            nonce_seed: 0,
            nonce_block: 1,
        }
    }

    fn keyed(history: usize, key: ReplicationKey, nonce_path: PathBuf, nonce_block: u64) -> Self {
        Self {
            history,
            key: Some(key),
            nonce_path: Some(nonce_path),
            nonce_seed: 10_000,
            nonce_block,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct ServerStats {
    accepted_connections: u64,
    active_connections: u64,
    snapshot_replies: u64,
    prediction_replies: u64,
    character_replies: u64,
    checkpoint_replies: u64,
    crafted_replies: u64,
    request_errors: u64,
}

struct ServerShared {
    server: ReplicationServer,
    latest: Option<TickSnapshot>,
    applied: (u64, u64),
    key: Option<ReplicationKey>,
    nonce_counter: Option<ServerNonceCounter>,
    crafted: VecDeque<Vec<u8>>,
    character_sequence: u64,
    checkpoint_sequence: u64,
    generated_nonces: Vec<u64>,
    stats: ServerStats,
}

impl ServerShared {
    fn allocate_nonce(&mut self) -> Result<u64, String> {
        let counter = self
            .nonce_counter
            .as_mut()
            .ok_or_else(|| "server has no keyed nonce counter".to_string())?;
        let nonce = counter
            .next_nonce()
            .map_err(|error| format!("allocate server nonce: {error}"))?;
        self.generated_nonces.push(nonce);
        Ok(nonce)
    }

    fn snapshot_reply(&mut self, baseline: SnapshotBaseline) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        if let Some(key) = self.key.clone() {
            let nonce = self.allocate_nonce()?;
            let reply = self
                .server
                .reply_authenticated(baseline, nonce, &key)
                .map_err(|error| format!("keyed snapshot reply: {error}"))?;
            reply
                .write_frame(&mut bytes, MAX_BYTES)
                .map_err(|error| format!("write keyed snapshot reply: {error}"))?;
        } else {
            let update = self
                .server
                .reply(baseline)
                .map_err(|error| format!("unkeyed snapshot reply: {error}"))?;
            update
                .write_frame(&mut bytes, MAX_BYTES)
                .map_err(|error| format!("write unkeyed snapshot reply: {error}"))?;
        }
        self.stats.snapshot_replies += 1;
        Ok(bytes)
    }

    fn prediction_reply(&mut self, baseline: SnapshotBaseline) -> Result<Vec<u8>, String> {
        let update = self
            .server
            .reply(baseline)
            .map_err(|error| format!("prediction update: {error}"))?;
        let state_tick = self
            .latest
            .as_ref()
            .ok_or_else(|| "prediction without published state".to_string())?
            .tick;
        let prediction = PredictionUpdate {
            applied_sequence: self.applied.0,
            applied_tick: self.applied.1,
            state_tick,
            update,
        };
        let mut bytes = Vec::new();
        if let Some(key) = self.key.clone() {
            let nonce = self.allocate_nonce()?;
            prediction
                .write_authenticated_frame(&mut bytes, nonce, &key, MAX_BYTES)
                .map_err(|error| format!("write prediction reply: {error}"))?;
        } else {
            prediction
                .write_frame(&mut bytes, MAX_BYTES)
                .map_err(|error| format!("write unkeyed prediction reply: {error}"))?;
        }
        self.stats.prediction_replies += 1;
        Ok(bytes)
    }

    fn next_record_parts(
        &mut self,
        kind: AuthenticatedRecordKind,
    ) -> Result<(u64, u64, Vec<u8>, Vec<u8>), String> {
        let state_tick = self.latest.as_ref().map_or(0, |snapshot| snapshot.tick);
        match kind {
            AuthenticatedRecordKind::Character => {
                self.character_sequence += 1;
                let sequence = self.character_sequence;
                let applied_tick = state_tick;
                let mut prefix = Vec::with_capacity(16);
                prefix.extend_from_slice(&sequence.to_be_bytes());
                prefix.extend_from_slice(&applied_tick.to_be_bytes());
                let mut payload = b"VXC1".to_vec();
                payload.extend_from_slice(&state_tick.to_be_bytes());
                payload.extend_from_slice(&sequence.to_be_bytes());
                payload.extend_from_slice(&applied_tick.to_be_bytes());
                Ok((sequence, state_tick, prefix, payload))
            }
            AuthenticatedRecordKind::Checkpoint => {
                self.checkpoint_sequence += 1;
                let sequence = self.checkpoint_sequence;
                let tick = state_tick;
                let applied_tick = state_tick;
                let mut prefix = Vec::with_capacity(24);
                prefix.extend_from_slice(&tick.to_be_bytes());
                prefix.extend_from_slice(&sequence.to_be_bytes());
                prefix.extend_from_slice(&applied_tick.to_be_bytes());
                let mut payload = b"VXSL\x01".to_vec();
                payload.extend_from_slice(&tick.to_be_bytes());
                payload.extend_from_slice(&sequence.to_be_bytes());
                Ok((sequence, state_tick, prefix, payload))
            }
            other => Err(format!("unsupported record family {other:?}")),
        }
    }

    fn record_reply(&mut self, kind: AuthenticatedRecordKind) -> Result<Vec<u8>, String> {
        let key = self
            .key
            .clone()
            .ok_or_else(|| "record request requires a keyed server".to_string())?;
        let (_, _, prefix, payload) = self.next_record_parts(kind)?;
        let nonce = self.allocate_nonce()?;
        let mut bytes = Vec::new();
        write_authenticated_record(&mut bytes, kind, &prefix, nonce, &payload, &key, MAX_BYTES)
            .map_err(|error| format!("write {kind:?} record: {error}"))?;
        match kind {
            AuthenticatedRecordKind::Character => self.stats.character_replies += 1,
            AuthenticatedRecordKind::Checkpoint => self.stats.checkpoint_replies += 1,
            _ => {}
        }
        Ok(bytes)
    }

    fn handle_request(&mut self, frame: &[u8]) -> Result<(Vec<u8>, bool), String> {
        if frame.len() == 18 && frame.starts_with(b"VXSB\x01") {
            let mut reader = frame;
            let baseline = SnapshotBaseline::read_request(&mut reader)
                .map_err(|error| format!("baseline request: {error}"))?;
            return Ok((self.snapshot_reply(baseline)?, false));
        }
        if frame.len() == 23 && frame.starts_with(b"VXSP\x02") {
            let mut reader = &frame[5..];
            let baseline = SnapshotBaseline::read_request(&mut reader)
                .map_err(|error| format!("prediction baseline request: {error}"))?;
            return Ok((self.prediction_reply(baseline)?, false));
        }
        if frame == REQUEST_CHARACTER {
            return Ok((
                self.record_reply(AuthenticatedRecordKind::Character)?,
                false,
            ));
        }
        if frame == REQUEST_CHECKPOINT {
            return Ok((
                self.record_reply(AuthenticatedRecordKind::Checkpoint)?,
                false,
            ));
        }
        if frame == REQUEST_CRAFTED {
            let batch = self
                .crafted
                .pop_front()
                .ok_or_else(|| "no crafted response queued".to_string())?;
            self.stats.crafted_replies += 1;
            return Ok((batch, true));
        }
        Err(format!(
            "unsupported server request frame len {}",
            frame.len()
        ))
    }
}

struct QualificationServer {
    addr: SocketAddr,
    shared: Arc<Mutex<ServerShared>>,
    shutdown: Arc<AtomicBool>,
    accept_handle: Option<JoinHandle<()>>,
    handlers: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

impl QualificationServer {
    fn start(config: ServerConfig) -> Self {
        let nonce_counter = match (&config.key, &config.nonce_path) {
            (Some(key), Some(path)) => Some(
                ServerNonceCounter::load_or_reserve(
                    path,
                    key,
                    config.nonce_seed,
                    config.nonce_block,
                )
                .expect("load server nonce counter"),
            ),
            _ => None,
        };
        let shared = Arc::new(Mutex::new(ServerShared {
            server: ReplicationServer::new(config.history, MAX_BYTES),
            latest: None,
            applied: (0, 0),
            key: config.key,
            nonce_counter,
            crafted: VecDeque::new(),
            character_sequence: 0,
            checkpoint_sequence: 0,
            generated_nonces: Vec::new(),
            stats: ServerStats::default(),
        }));
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind tcp qualification server");
        listener
            .set_nonblocking(true)
            .expect("server listener nonblocking");
        let addr = listener.local_addr().expect("server local addr");
        let shutdown = Arc::new(AtomicBool::new(false));
        let handlers: Arc<Mutex<Vec<JoinHandle<()>>>> = Arc::new(Mutex::new(Vec::new()));
        let accept_shared = Arc::clone(&shared);
        let accept_shutdown = Arc::clone(&shutdown);
        let accept_handlers = Arc::clone(&handlers);
        let accept_handle = thread::Builder::new()
            .name("voxy-test-tcp-server".into())
            .spawn(move || {
                server_accept_loop(listener, accept_shared, accept_shutdown, accept_handlers);
            })
            .expect("spawn server accept thread");
        Self {
            addr,
            shared,
            shutdown,
            accept_handle: Some(accept_handle),
            handlers,
        }
    }

    fn addr(&self) -> SocketAddr {
        self.addr
    }

    fn publish(&self, snapshot: TickSnapshot) {
        let mut shared = self.shared.lock().expect("server shared lock");
        shared.latest = Some(snapshot.clone());
        shared
            .server
            .publish(snapshot)
            .expect("publish server snapshot");
    }

    fn set_applied(&self, sequence: u64, tick: u64) {
        self.shared.lock().expect("server shared lock").applied = (sequence, tick);
    }

    fn applied(&self) -> (u64, u64) {
        self.shared.lock().expect("server shared lock").applied
    }

    fn latest_snapshot(&self) -> TickSnapshot {
        self.shared
            .lock()
            .expect("server shared lock")
            .latest
            .clone()
            .expect("server has published state")
    }

    fn allocate_nonce(&self) -> u64 {
        self.shared
            .lock()
            .expect("server shared lock")
            .allocate_nonce()
            .expect("allocate crafted server nonce")
    }

    fn record_parts(&self, kind: AuthenticatedRecordKind) -> (u64, u64, Vec<u8>, Vec<u8>) {
        self.shared
            .lock()
            .expect("server shared lock")
            .next_record_parts(kind)
            .expect("record parts")
    }

    fn push_crafted(&self, batch: Vec<u8>) {
        self.shared
            .lock()
            .expect("server shared lock")
            .crafted
            .push_back(batch);
    }

    fn generated_nonces(&self) -> Vec<u64> {
        self.shared
            .lock()
            .expect("server shared lock")
            .generated_nonces
            .clone()
    }

    fn stats(&self) -> ServerStats {
        self.shared
            .lock()
            .expect("server shared lock")
            .stats
            .clone()
    }

    fn shutdown(&mut self) -> ServerStats {
        self.shutdown.store(true, Ordering::Release);
        if let Some(handle) = self.accept_handle.take() {
            handle.join().expect("server accept thread joined");
        }
        let mut handlers = self.handlers.lock().expect("server handlers lock");
        for handle in handlers.drain(..) {
            handle.join().expect("server connection thread joined");
        }
        drop(handlers);
        self.stats()
    }
}

impl Drop for QualificationServer {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

fn server_accept_loop(
    listener: TcpListener,
    shared: Arc<Mutex<ServerShared>>,
    shutdown: Arc<AtomicBool>,
    handlers: Arc<Mutex<Vec<JoinHandle<()>>>>,
) {
    loop {
        if shutdown.load(Ordering::Acquire) {
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let shutdown = Arc::clone(&shutdown);
                let conn_shared = Arc::clone(&shared);
                let handle = thread::Builder::new()
                    .name("voxy-test-tcp-server-conn".into())
                    .spawn(move || {
                        conn_shared
                            .lock()
                            .expect("server shared lock")
                            .stats
                            .accepted_connections += 1;
                        conn_shared
                            .lock()
                            .expect("server shared lock")
                            .stats
                            .active_connections += 1;
                        server_connection(stream, &conn_shared, &shutdown);
                        let mut shared = conn_shared.lock().expect("server shared lock");
                        shared.stats.active_connections =
                            shared.stats.active_connections.saturating_sub(1);
                    });
                match handle {
                    Ok(handle) => handlers.lock().expect("server handlers lock").push(handle),
                    Err(_) => {
                        let mut shared = shared.lock().expect("server shared lock");
                        shared.stats.request_errors += 1;
                    }
                }
                handlers
                    .lock()
                    .expect("server handlers lock")
                    .retain(|handle| !handle.is_finished());
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(1));
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

fn server_connection(
    mut stream: TcpStream,
    shared: &Arc<Mutex<ServerShared>>,
    shutdown: &Arc<AtomicBool>,
) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(20)));
    let _ = stream.set_write_timeout(Some(CONNECT_TIMEOUT));
    let mut buffer = Vec::new();
    loop {
        if shutdown.load(Ordering::Acquire) {
            break;
        }
        let Some(frame) = read_server_request(&mut stream, &mut buffer, shutdown) else {
            break;
        };
        let response = {
            let mut shared = shared.lock().expect("server shared lock");
            shared.handle_request(&frame)
        };
        match response {
            Ok((bytes, close)) => {
                if stream.write_all(&bytes).is_err() || stream.flush().is_err() {
                    break;
                }
                if close {
                    break;
                }
            }
            Err(_) => {
                shared
                    .lock()
                    .expect("server shared lock")
                    .stats
                    .request_errors += 1;
                break;
            }
        }
    }
}

fn read_server_request(
    stream: &mut TcpStream,
    buffer: &mut Vec<u8>,
    shutdown: &Arc<AtomicBool>,
) -> Option<Vec<u8>> {
    loop {
        match request_frame_len(buffer) {
            Ok(Some(len)) => {
                let frame = buffer.drain(..len).collect::<Vec<_>>();
                return Some(frame);
            }
            Ok(None) => {}
            Err(_) => return None,
        }
        if shutdown.load(Ordering::Acquire) {
            return None;
        }
        let mut chunk = [0u8; 4096];
        match stream.read(&mut chunk) {
            Ok(0) => return None,
            Ok(read) => buffer.extend_from_slice(&chunk[..read]),
            Err(error)
                if error.kind() == io::ErrorKind::WouldBlock
                    || error.kind() == io::ErrorKind::TimedOut
                    || error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

// ---------------------------------------------------------------------------
// Unkeyed snapshot qualification over real TCP
// ---------------------------------------------------------------------------

#[derive(Default, Debug)]
struct TcpTally {
    attempts: usize,
    frames: usize,
    full: usize,
    delta: usize,
    uptodate: usize,
    rejected: usize,
    read_errors: usize,
    timeouts: usize,
    retries: usize,
}

impl TcpTally {
    fn record_attempt(
        &mut self,
        accepted: &[SnapshotKind],
        rejected: usize,
        read_error: Option<&str>,
    ) {
        self.attempts += 1;
        if accepted.is_empty() {
            self.retries += 1;
        }
        self.rejected += rejected;
        for kind in accepted {
            self.frames += 1;
            match kind {
                SnapshotKind::Full => self.full += 1,
                SnapshotKind::Delta => self.delta += 1,
                SnapshotKind::UpToDate => self.uptodate += 1,
            }
        }
        if let Some(error) = read_error
            && accepted.is_empty()
        {
            self.read_errors += 1;
            if error.contains("TimedOut") || error.contains("WouldBlock") {
                self.timeouts += 1;
            }
        }
    }
}

struct UnkeyedAttempt {
    accepted: Vec<SnapshotKind>,
    rejected: usize,
    read_error: Option<String>,
}

fn unkeyed_round(
    address: SocketAddr,
    client: &mut ReplicationClient,
    timeout: Duration,
) -> UnkeyedAttempt {
    let mut attempt = UnkeyedAttempt {
        accepted: Vec::new(),
        rejected: 0,
        read_error: None,
    };
    let mut stream = match connect_stream(address, timeout) {
        Ok(stream) => stream,
        Err(error) => {
            attempt.read_error = Some(format!("connect {error}"));
            return attempt;
        }
    };
    let mut request = Vec::new();
    client
        .request()
        .write_request(&mut request)
        .expect("encode baseline request");
    if let Err(error) = write_request_frame(&mut stream, &request) {
        attempt.read_error = Some(format!("write {error}"));
        return attempt;
    }
    let (frames, read_error) = read_frames_until_drain(&mut stream, timeout, DRAIN_TIMEOUT);
    for raw in frames {
        match SnapshotUpdate::read_frame(&mut raw.as_slice(), MAX_BYTES) {
            Ok(update) => {
                let kind = update_kind(&update);
                match client.accept(update) {
                    Ok(()) => attempt.accepted.push(kind),
                    Err(_) => attempt.rejected += 1,
                }
            }
            Err(_) => attempt.rejected += 1,
        }
    }
    attempt.read_error = read_error;
    attempt
}

fn drive_unkeyed_state(
    address: SocketAddr,
    client: &mut ReplicationClient,
    target_tick: u64,
    stop_on_up_to_date: bool,
    tally: &mut TcpTally,
    deadline: Instant,
) {
    loop {
        if stop_on_up_to_date {
            let latest = client.confirmed().map(|snapshot| snapshot.tick);
            if latest != Some(target_tick) {
                // Reconnect/resync before looking for the steady-state ack.
                if tally.uptodate > 0 {
                    return;
                }
            }
        } else if client.confirmed().map(|snapshot| snapshot.tick) == Some(target_tick) {
            return;
        }
        assert!(
            tally.attempts < MAX_ATTEMPTS && Instant::now() < deadline,
            "unkeyed TCP state did not converge: confirmed={:?}, target={target_tick}, up_to_date={stop_on_up_to_date}, tally={tally:?}",
            client.confirmed().map(|snapshot| snapshot.tick)
        );
        let tick_before = client.confirmed().map(|snapshot| snapshot.tick);
        let attempt = unkeyed_round(address, client, CLIENT_TIMEOUT);
        assert_tick_not_regressed(
            tick_before,
            client.confirmed().map(|snapshot| snapshot.tick),
            "unkeyed snapshot",
        );
        let hit_up_to_date = stop_on_up_to_date
            && attempt.accepted.contains(&SnapshotKind::UpToDate)
            && client.confirmed().map(|snapshot| snapshot.tick) == Some(target_tick);
        tally.record_attempt(
            &attempt.accepted,
            attempt.rejected,
            attempt.read_error.as_deref(),
        );
        if hit_up_to_date {
            return;
        }
    }
}

#[test]
fn unkeyed_snapshot_faults_over_real_tcp() {
    let started = Instant::now();
    let deadline = started + Duration::from_secs(10);
    let mut server = QualificationServer::start(ServerConfig::unkeyed(4));
    let mut proxy = FaultProxy::start(server.addr(), FaultConfig::lossy(0x57A1_0001));
    let mut client = ReplicationClient::new();
    let mut tally = TcpTally::default();

    for tick in 1..=4 {
        server.publish(scene_snapshot(0, tick));
    }
    drive_unkeyed_state(proxy.addr(), &mut client, 4, false, &mut tally, deadline);
    assert_eq!(client.confirmed().cloned(), Some(scene_snapshot(0, 4)));

    // New authoritative tick arrives after the client confirmed tick 4: the next
    // reply is a delta from the retained tick-4 baseline.
    server.publish(scene_snapshot(0, 5));
    let deltas_before = tally.delta;
    drive_unkeyed_state(proxy.addr(), &mut client, 5, false, &mut tally, deadline);
    assert_eq!(client.confirmed().cloned(), Some(scene_snapshot(0, 5)));
    assert!(
        tally.delta > deltas_before,
        "tick 4 -> 5 must be delivered as a delta: {tally:?}"
    );

    // No new state: a request at tick 5 must exercise the up-to-date path.
    drive_unkeyed_state(proxy.addr(), &mut client, 5, true, &mut tally, deadline);
    assert!(
        tally.uptodate > 0,
        "steady-state request must receive up-to-date: {tally:?}"
    );
    assert_eq!(client.confirmed().cloned(), Some(scene_snapshot(0, 5)));

    // Publish more ticks than history retains; tick 5 is evicted, so the stale
    // baseline request must fall back to a full snapshot resync.
    for tick in 6..=9 {
        server.publish(scene_snapshot(0, tick));
    }
    let fulls_before = tally.full;
    drive_unkeyed_state(proxy.addr(), &mut client, 9, false, &mut tally, deadline);
    assert!(
        tally.full > fulls_before,
        "evicted baseline must full-resync: {tally:?}"
    );
    let expected = scene_snapshot(0, 9);
    assert_eq!(client.confirmed().cloned(), Some(expected.clone()));
    assert_eq!(client.confirmed().expect("confirmed").tick, expected.tick);
    assert_eq!(
        client.confirmed().expect("confirmed").state_crc32c,
        expected.state_crc32c
    );
    assert_eq!(
        client.confirmed().expect("confirmed").document,
        expected.document
    );

    // Reconnect: reset forces a full request and converges to the same state.
    client.reset();
    assert_eq!(client.request(), SnapshotBaseline::Full);
    drive_unkeyed_state(proxy.addr(), &mut client, 9, false, &mut tally, deadline);
    let server_latest = server.latest_snapshot();
    assert_eq!(client.confirmed().cloned(), Some(expected));
    assert_eq!(client.confirmed().cloned(), Some(server_latest));
    assert!(tally.full > 0 && tally.delta > 0 && tally.uptodate > 0);
    assert!(tally.attempts < MAX_ATTEMPTS);
    assert!(
        tally.timeouts > 0,
        "the injected first-reply stall must surface as a read timeout/retry: {tally:?}"
    );

    let proxy_stats = proxy.shutdown();
    let server_stats = server.shutdown();
    assert!(
        proxy_stats.lost_requests + proxy_stats.lost_replies > 0,
        "{proxy_stats:?}"
    );
    assert!(proxy_stats.duplicated_replies > 0, "{proxy_stats:?}");
    assert!(proxy_stats.stalls >= 1, "{proxy_stats:?}");
    assert!(proxy_stats.max_reply_depth <= 8, "{proxy_stats:?}");
    assert!(proxy_stats.max_planned_latency_ms >= 1, "{proxy_stats:?}");
    assert_eq!(proxy_stats.active_connections, 0, "{proxy_stats:?}");
    assert_eq!(server_stats.active_connections, 0, "{server_stats:?}");
    assert!(server_stats.snapshot_replies > 0, "{server_stats:?}");
    assert_eq!(server_stats.request_errors, 0, "{server_stats:?}");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(10),
        "bounded wall clock: {elapsed:?}"
    );
    eprintln!(
        "unkeyed TCP: attempts={} retries={} full={} delta={} uptime={} rejected={} timeouts={} proxy_lost={} dup={} stall={} max_queue={} elapsed={:?}",
        tally.attempts,
        tally.retries,
        tally.full,
        tally.delta,
        tally.uptodate,
        tally.rejected,
        tally.timeouts,
        proxy_stats.lost_requests + proxy_stats.lost_replies,
        proxy_stats.duplicated_replies,
        proxy_stats.stalls,
        proxy_stats.max_reply_depth,
        elapsed
    );
}

// ---------------------------------------------------------------------------
// Keyed snapshot session helpers (real ReplicationClient + persistent watermark)
// ---------------------------------------------------------------------------

struct SnapshotSession {
    key: ReplicationKey,
    client: ReplicationClient,
    watermark: NonceWatermark,
    persistent: PersistentWatermark,
    accepted: Vec<(Vec<u8>, SnapshotKind, u64)>,
    rejected: Vec<String>,
}

impl SnapshotSession {
    fn with_persistent(path: &Path, key: ReplicationKey) -> Self {
        let persistent = PersistentWatermark::load(path, &key).expect("load snapshot watermark");
        let watermark = NonceWatermark::from_last(persistent.last());
        Self {
            key,
            client: ReplicationClient::new(),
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

    fn handle_frame(&mut self, bytes: &[u8]) -> Result<SnapshotKind, String> {
        let mut reader = bytes;
        let reply = AuthenticatedReply::read_frame(&mut reader, MAX_BYTES)
            .map_err(|error| self.reject(format!("decode snapshot: {error}")))?;
        let nonce = reply.nonce;
        let kind = update_kind(&reply.update);
        if self.watermark.last().is_some_and(|last| nonce <= last)
            || self.persistent.last().is_some_and(|last| nonce <= last)
        {
            return Err(self.reject(format!("replay snapshot nonce {nonce}")));
        }
        if let Err(error) = self.client.accept_authenticated(reply, &self.key) {
            return Err(self.reject(error.to_string()));
        }
        if let Err(error) = self.persistent.accept(nonce) {
            return Err(self.reject(format!("persistent watermark: {error}")));
        }
        if let Err(error) = self.watermark.accept(nonce) {
            return Err(self.reject(format!("watermark: {error}")));
        }
        self.accepted.push((bytes.to_vec(), kind, nonce));
        Ok(kind)
    }

    fn confirmed(&self) -> Option<&TickSnapshot> {
        self.client.confirmed()
    }

    fn persistent_last(&self) -> Option<u64> {
        self.persistent.last()
    }

    fn last_accepted_nonce(&self) -> Option<u64> {
        self.accepted.last().map(|(_, _, nonce)| *nonce)
    }
}

struct SnapshotRound {
    accepted: Vec<SnapshotKind>,
    rejected: usize,
    read_error: Option<String>,
}

fn keyed_snapshot_round(
    address: SocketAddr,
    session: &mut SnapshotSession,
    timeout: Duration,
) -> SnapshotRound {
    let mut round = SnapshotRound {
        accepted: Vec::new(),
        rejected: 0,
        read_error: None,
    };
    let mut stream = match connect_stream(address, timeout) {
        Ok(stream) => stream,
        Err(error) => {
            round.read_error = Some(format!("connect {error}"));
            return round;
        }
    };
    let mut request = Vec::new();
    session
        .client
        .request()
        .write_request(&mut request)
        .expect("encode keyed snapshot baseline");
    if let Err(error) = write_request_frame(&mut stream, &request) {
        round.read_error = Some(format!("write {error}"));
        return round;
    }
    let (frames, read_error) = read_frames_until_drain(&mut stream, timeout, DRAIN_TIMEOUT);
    for raw in frames {
        match session.handle_frame(&raw) {
            Ok(kind) => round.accepted.push(kind),
            Err(_) => round.rejected += 1,
        }
    }
    round.read_error = read_error;
    round
}

fn drive_keyed_snapshot(
    address: SocketAddr,
    session: &mut SnapshotSession,
    target_tick: u64,
    stop_on_up_to_date: bool,
    tally: &mut TcpTally,
    deadline: Instant,
) {
    loop {
        if stop_on_up_to_date {
            if session.confirmed().map(|snapshot| snapshot.tick) == Some(target_tick)
                && tally.uptodate > 0
            {
                return;
            }
        } else if session.confirmed().map(|snapshot| snapshot.tick) == Some(target_tick) {
            return;
        }
        assert!(
            tally.attempts < MAX_ATTEMPTS && Instant::now() < deadline,
            "keyed snapshot did not converge: confirmed={:?}, target={target_tick}, uptodate={stop_on_up_to_date}, tally={tally:?}, rejected={:?}",
            session.confirmed().map(|snapshot| snapshot.tick),
            session.rejected
        );
        let tick_before = session.confirmed().map(|snapshot| snapshot.tick);
        let round = keyed_snapshot_round(address, session, CLIENT_TIMEOUT);
        assert_tick_not_regressed(
            tick_before,
            session.confirmed().map(|snapshot| snapshot.tick),
            "keyed snapshot",
        );
        let hit_up_to_date = stop_on_up_to_date
            && round.accepted.contains(&SnapshotKind::UpToDate)
            && session.confirmed().map(|snapshot| snapshot.tick) == Some(target_tick);
        tally.record_attempt(&round.accepted, round.rejected, round.read_error.as_deref());
        if hit_up_to_date {
            return;
        }
    }
}

fn crafted_exchange(
    server: &QualificationServer,
    proxy_addr: SocketAddr,
    batch: Vec<u8>,
) -> Vec<Vec<u8>> {
    server.push_crafted(batch);
    let mut stream = connect_stream(proxy_addr, REPLY_TIMEOUT).expect("connect crafted exchange");
    write_request_frame(&mut stream, &REQUEST_CRAFTED).expect("write crafted request");
    let (frames, _) = read_frames_until_drain(&mut stream, REPLY_TIMEOUT, DRAIN_TIMEOUT);
    frames
}

fn snapshot_signed_frame(key: &ReplicationKey, nonce: u64, update: SnapshotUpdate<'_>) -> Vec<u8> {
    let mut bytes = Vec::new();
    key.sign(nonce, update)
        .expect("sign snapshot frame")
        .write_frame(&mut bytes, MAX_BYTES)
        .expect("write signed snapshot frame");
    bytes
}

fn assert_snapshot_crafted_rejected(
    session: &mut SnapshotSession,
    server: &QualificationServer,
    proxy_addr: SocketAddr,
    batch: Vec<u8>,
    expected_error: &str,
) {
    let before_state = session.confirmed().cloned();
    let before_nonce = session.persistent_last();
    let frames = crafted_exchange(server, proxy_addr, batch);
    assert_eq!(frames.len(), 1, "one crafted snapshot frame expected");
    let error = session
        .handle_frame(&frames[0])
        .expect_err("crafted snapshot frame must be rejected");
    assert!(
        error.to_lowercase().contains(expected_error),
        "unexpected crafted snapshot rejection: {error}"
    );
    assert_eq!(session.confirmed().cloned(), before_state);
    assert_eq!(session.persistent_last(), before_nonce);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one transport qualification covers keyed full/delta/up-to-date/resync, persistent watermark, crafted replay/tamper/wrong-key/wrong-nonce/divergent/duplicate rejection and reconnect"
)]
fn keyed_snapshot_faults_and_injections_over_real_tcp() {
    let started = Instant::now();
    let deadline = started + Duration::from_secs(15);
    let dir = TempDir::new("keyed-snapshot");
    let nonce_path = dir.path().join("server.auth.nonce");
    let watermark_path = dir.path().join("client.auth.watermark");
    let key = ReplicationKey::from_bytes([0x6b; 32]);
    let other = ReplicationKey::from_bytes([0x6c; 32]);
    let block_size = 5_u64;
    let mut server = QualificationServer::start(ServerConfig::keyed(
        4,
        key.clone(),
        nonce_path.clone(),
        block_size,
    ));
    let mut proxy = FaultProxy::start(server.addr(), FaultConfig::lossy(0x57A1_0002));
    let mut session = SnapshotSession::with_persistent(&watermark_path, key.clone());
    let mut tally = TcpTally::default();
    for tick in 1..=4 {
        server.publish(scene_snapshot(0, tick));
    }

    drive_keyed_snapshot(proxy.addr(), &mut session, 4, false, &mut tally, deadline);
    assert_eq!(session.confirmed().cloned(), Some(scene_snapshot(0, 4)));

    server.publish(scene_snapshot(0, 5));
    let deltas_before = tally.delta;
    drive_keyed_snapshot(proxy.addr(), &mut session, 5, false, &mut tally, deadline);
    assert_eq!(session.confirmed().cloned(), Some(scene_snapshot(0, 5)));
    assert!(
        tally.delta > deltas_before,
        "keyed tick 4 -> 5 must be a delta: {tally:?}"
    );

    drive_keyed_snapshot(proxy.addr(), &mut session, 5, true, &mut tally, deadline);
    assert!(
        tally.uptodate > 0,
        "keyed steady-state request must receive up-to-date: {tally:?}"
    );

    for tick in 6..=9 {
        server.publish(scene_snapshot(0, tick));
    }
    let fulls_before = tally.full;
    drive_keyed_snapshot(proxy.addr(), &mut session, 9, false, &mut tally, deadline);
    let latest = scene_snapshot(0, 9);
    assert_eq!(session.confirmed().cloned(), Some(latest.clone()));
    assert!(
        tally.full > fulls_before,
        "keyed evicted baseline must full-resync: {tally:?}"
    );
    assert!(tally.full > 0 && tally.delta > 0 && tally.uptodate > 0);
    let proxy_stats = proxy.shutdown();
    assert!(
        tally.rejected > 0,
        "lossy/duplicated signed frames must include rejected replay/stale frames: {tally:?}"
    );
    assert!(
        tally.timeouts > 0,
        "the injected first-reply stall must time out and retry: {tally:?}"
    );
    assert!(
        session
            .accepted
            .windows(2)
            .all(|pair| pair[0].2 < pair[1].2),
        "accepted snapshot nonces must strictly increase"
    );
    let snapshot_last = session
        .last_accepted_nonce()
        .expect("snapshot frames accepted");
    assert_eq!(session.persistent_last(), Some(snapshot_last));
    assert_eq!(persistent_last(&watermark_path, &key), Some(snapshot_last));
    assert!(!session.rejected.is_empty());
    let old_full_frame = session
        .accepted
        .iter()
        .find(|(_, kind, _)| *kind == SnapshotKind::Full)
        .map_or_else(|| session.accepted[0].0.clone(), |(raw, _, _)| raw.clone());

    assert!(
        proxy_stats.lost_requests + proxy_stats.lost_replies > 0,
        "{proxy_stats:?}"
    );
    assert!(proxy_stats.duplicated_replies > 0, "{proxy_stats:?}");
    assert!(proxy_stats.stalls >= 1, "{proxy_stats:?}");
    assert!(proxy_stats.max_reply_depth <= 8, "{proxy_stats:?}");
    assert_eq!(proxy_stats.active_connections, 0, "{proxy_stats:?}");

    // Clean proxy for deterministic crafted injections and reconnect.
    let mut clean = FaultProxy::start(server.addr(), FaultConfig::clean(0x57A1_00C2));

    // Replay of an accepted frame is rejected by the persistent watermark.
    assert_snapshot_crafted_rejected(
        &mut session,
        &server,
        clean.addr(),
        old_full_frame.clone(),
        "replay",
    );

    // Tampered tag on a fresh nonce is rejected by snapshot-domain tag check.
    let mut tampered =
        snapshot_signed_frame(&key, server.allocate_nonce(), SnapshotUpdate::UpToDate);
    tampered[AUTHENTICATED_HEADER.len() + 8] ^= 0x80;
    assert_snapshot_crafted_rejected(
        &mut session,
        &server,
        clean.addr(),
        tampered,
        "authentication",
    );

    // Wrong key with a fresh nonce.
    let wrong_key =
        snapshot_signed_frame(&other, server.allocate_nonce(), SnapshotUpdate::UpToDate);
    assert_snapshot_crafted_rejected(
        &mut session,
        &server,
        clean.addr(),
        wrong_key,
        "authentication",
    );

    // Wrong (older/equal) nonce signed with the right key still replays.
    let wrong_nonce = snapshot_signed_frame(&key, snapshot_last, SnapshotUpdate::UpToDate);
    assert_snapshot_crafted_rejected(&mut session, &server, clean.addr(), wrong_nonce, "replay");

    // Divergent full for the confirmed tick with a fresh nonce must not replace
    // authoritative state or advance the watermark.
    let divergent = snapshot_signed_frame(
        &key,
        server.allocate_nonce(),
        owned_full(scene_snapshot(1, 9)),
    );
    assert_snapshot_crafted_rejected(
        &mut session,
        &server,
        clean.addr(),
        divergent,
        "authoritative state changed within a confirmed tick",
    );

    // Duplicate delivered signed frames: first accepted (higher nonce advances
    // only on acceptance), second is rejected as replay without state change.
    let duplicate_nonce = server.allocate_nonce();
    let duplicate_frame = snapshot_signed_frame(&key, duplicate_nonce, SnapshotUpdate::UpToDate);
    let mut duplicate_batch = duplicate_frame.clone();
    duplicate_batch.extend_from_slice(&duplicate_frame);
    let frames = crafted_exchange(&server, clean.addr(), duplicate_batch);
    assert_eq!(frames.len(), 2, "both duplicated frames must be observed");
    let before_state = session.confirmed().cloned();
    let kind = session
        .handle_frame(&frames[0])
        .expect("first duplicate must be accepted");
    assert_eq!(kind, SnapshotKind::UpToDate);
    assert_eq!(session.persistent_last(), Some(duplicate_nonce));
    let error = session
        .handle_frame(&frames[1])
        .expect_err("duplicate replay must be rejected");
    assert!(error.to_lowercase().contains("replay"), "{error}");
    assert_eq!(session.confirmed().cloned(), before_state);
    assert_eq!(session.persistent_last(), Some(duplicate_nonce));
    let last_after_duplicate = duplicate_nonce;

    // Reconnect: a new session reloads the persistent watermark; old frames are
    // rejected and fresh frames continue above the persisted high-water.
    let mut reconnected = SnapshotSession::with_persistent(&watermark_path, key.clone());
    assert_eq!(reconnected.persistent_last(), Some(last_after_duplicate));
    let replay_frames = crafted_exchange(&server, clean.addr(), old_full_frame.clone());
    assert_eq!(replay_frames.len(), 1);
    let error = reconnected
        .handle_frame(&replay_frames[0])
        .expect_err("old frame must replay-reject after reconnect");
    assert!(error.to_lowercase().contains("replay"), "{error}");
    assert_eq!(reconnected.persistent_last(), Some(last_after_duplicate));
    assert_eq!(reconnected.confirmed(), None);

    let mut stream = connect_stream(clean.addr(), REPLY_TIMEOUT).expect("connect reconnect");
    let mut request = Vec::new();
    reconnected
        .client
        .request()
        .write_request(&mut request)
        .expect("encode reconnect baseline");
    write_request_frame(&mut stream, &request).expect("write reconnect request");
    let (frames, _) = read_frames_until_drain(&mut stream, REPLY_TIMEOUT, DRAIN_TIMEOUT);
    assert!(!frames.is_empty());
    for frame in frames {
        let _ = reconnected.handle_frame(&frame);
    }
    assert_eq!(reconnected.confirmed().cloned(), Some(latest));
    assert_eq!(
        reconnected.confirmed().cloned(),
        Some(server.latest_snapshot())
    );
    let reconnect_nonce = reconnected
        .last_accepted_nonce()
        .expect("reconnect snapshot accepted");
    assert!(reconnect_nonce > last_after_duplicate);
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(reconnect_nonce)
    );

    let clean_stats = clean.shutdown();
    let server_stats = server.shutdown();
    assert_eq!(clean_stats.active_connections, 0, "{clean_stats:?}");
    assert_eq!(server_stats.active_connections, 0, "{server_stats:?}");
    assert_eq!(server_stats.request_errors, 0, "{server_stats:?}");
    assert!(server_stats.crafted_replies >= 7, "{server_stats:?}");
    let nonces = server.generated_nonces();
    assert!(
        nonces.windows(2).all(|pair| pair[0] < pair[1]),
        "server nonces must be strictly monotonic: {nonces:?}"
    );
    assert!(
        nonces.len() > usize::try_from(block_size).unwrap(),
        "faults/crafted replies must roll the server nonce block: {nonces:?}"
    );
    assert!(
        nonces.last().copied().unwrap() >= reconnect_nonce,
        "server nonces must cover accepted watermark: {nonces:?} vs {reconnect_nonce}"
    );
    assert_server_nonce_block_covers(&nonce_path, &key, *nonces.last().unwrap());
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(15),
        "bounded wall clock: {elapsed:?}"
    );
    eprintln!(
        "keyed snapshot TCP: attempts={} retries={} full={} delta={} uptime={} rejected={} timeouts={} proxy_lost={} dup={} stall={} server_nonces={} elapsed={:?}",
        tally.attempts,
        tally.retries,
        tally.full,
        tally.delta,
        tally.uptodate,
        tally.rejected,
        tally.timeouts,
        proxy_stats.lost_requests + proxy_stats.lost_replies,
        proxy_stats.duplicated_replies,
        proxy_stats.stalls,
        nonces.len(),
        elapsed
    );
}

// ---------------------------------------------------------------------------
// Keyed prediction qualification over real TCP
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct PredictionAccepted {
    raw: Vec<u8>,
    kind: SnapshotKind,
    nonce: Option<u64>,
    state_tick: Option<u64>,
    ack: (u64, u64),
}

struct PredictionRound {
    accepted: Vec<PredictionAccepted>,
    rejected: usize,
    read_error: Option<String>,
}

#[derive(Default, Debug)]
struct PredictionTally {
    attempts: usize,
    accepted_frames: usize,
    full: usize,
    delta: usize,
    uptodate: usize,
    rejected: usize,
    read_errors: usize,
    timeouts: usize,
    retries: usize,
    raw_accepted: Vec<Vec<u8>>,
    nonces: Vec<u64>,
    state_ticks: Vec<u64>,
    acks: Vec<(u64, u64)>,
}

impl PredictionTally {
    fn record_attempt(&mut self, round: &PredictionRound) {
        self.attempts += 1;
        if round.accepted.is_empty() {
            self.retries += 1;
        }
        self.rejected += round.rejected;
        for accepted in &round.accepted {
            self.accepted_frames += 1;
            match accepted.kind {
                SnapshotKind::Full => self.full += 1,
                SnapshotKind::Delta => self.delta += 1,
                SnapshotKind::UpToDate => self.uptodate += 1,
            }
            if let Some(nonce) = accepted.nonce {
                self.nonces.push(nonce);
            }
            if let Some(tick) = accepted.state_tick {
                self.state_ticks.push(tick);
            }
            self.acks.push(accepted.ack);
            self.raw_accepted.push(accepted.raw.clone());
        }
        if let Some(error) = &round.read_error
            && round.accepted.is_empty()
        {
            self.read_errors += 1;
            if error.contains("TimedOut") || error.contains("WouldBlock") {
                self.timeouts += 1;
            }
        }
    }
}

fn prediction_round(
    address: SocketAddr,
    client: &mut AuthenticatedPredictionClient,
    registry: &ComponentRegistry,
    timeout: Duration,
) -> PredictionRound {
    let mut round = PredictionRound {
        accepted: Vec::new(),
        rejected: 0,
        read_error: None,
    };
    let mut stream = match connect_stream(address, timeout) {
        Ok(stream) => stream,
        Err(error) => {
            round.read_error = Some(format!("connect {error}"));
            return round;
        }
    };
    let mut request = Vec::new();
    PredictionUpdate::write_request(client.baseline(), &mut request)
        .expect("encode prediction request");
    if let Err(error) = write_request_frame(&mut stream, &request) {
        round.read_error = Some(format!("write {error}"));
        return round;
    }
    let (frames, read_error) = read_frames_until_drain(&mut stream, timeout, DRAIN_TIMEOUT);
    for raw in frames {
        let mut decoded_reader = raw.as_slice();
        let Ok(decoded) = AuthenticatedPredictionReply::read_frame(&mut decoded_reader, MAX_BYTES)
        else {
            round.rejected += 1;
            continue;
        };
        let kind = update_kind(&decoded.reply.update);
        let mut accept_reader = raw.as_slice();
        match client.accept_frame(&mut accept_reader, MAX_BYTES, registry, 8) {
            Ok(_) => round.accepted.push(PredictionAccepted {
                raw,
                kind,
                nonce: client.last_nonce(),
                state_tick: client.state_tick(),
                ack: client.applied_input(),
            }),
            Err(_) => round.rejected += 1,
        }
    }
    round.read_error = read_error;
    round
}

fn drive_prediction_state(
    address: SocketAddr,
    client: &mut AuthenticatedPredictionClient,
    registry: &ComponentRegistry,
    target: (u64, (u64, u64)),
    stop_on_up_to_date: bool,
    tally: &mut PredictionTally,
    deadline: Instant,
) {
    let (target_tick, target_ack) = target;
    loop {
        let state_tick = client.state_tick();
        let ack = client.applied_input();
        if stop_on_up_to_date {
            if state_tick == Some(target_tick) && ack == target_ack && tally.uptodate > 0 {
                return;
            }
        } else if state_tick == Some(target_tick) && ack == target_ack {
            return;
        }
        assert!(
            tally.attempts < MAX_ATTEMPTS && Instant::now() < deadline,
            "keyed prediction did not converge: state={state_tick:?}, ack={ack:?}, target=({target_tick}, {target_ack:?}), tally={tally:?}"
        );
        let round = prediction_round(address, client, registry, CLIENT_TIMEOUT);
        let hit_up_to_date = stop_on_up_to_date
            && round
                .accepted
                .iter()
                .any(|accepted| accepted.kind == SnapshotKind::UpToDate)
            && client.state_tick() == Some(target_tick)
            && client.applied_input() == target_ack;
        tally.record_attempt(&round);
        if hit_up_to_date {
            return;
        }
    }
}

fn prediction_signed_frame(
    key: &ReplicationKey,
    nonce: u64,
    prediction: &PredictionUpdate<'_>,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    prediction
        .write_authenticated_frame(&mut bytes, nonce, key, MAX_BYTES)
        .expect("write signed prediction frame");
    bytes
}

fn assert_prediction_crafted_rejected(
    predictor: &mut AuthenticatedPredictionClient,
    server: &QualificationServer,
    proxy_addr: SocketAddr,
    registry: &ComponentRegistry,
    batch: Vec<u8>,
    expected_error: &str,
) {
    let before_state = predictor.confirmed_state();
    let before_ack = predictor.applied_input();
    let before_nonce = predictor.last_nonce();
    let before_persistent = predictor.persistent_last();
    let frames = crafted_exchange(server, proxy_addr, batch);
    assert_eq!(frames.len(), 1, "one crafted prediction frame expected");
    let mut reader = frames[0].as_slice();
    let error = predictor
        .accept_frame(&mut reader, MAX_BYTES, registry, 8)
        .expect_err("crafted prediction frame must be rejected");
    assert!(
        error.to_string().to_lowercase().contains(expected_error),
        "unexpected crafted prediction rejection: {error}"
    );
    assert_eq!(predictor.confirmed_state(), before_state);
    assert_eq!(predictor.applied_input(), before_ack);
    assert_eq!(predictor.last_nonce(), before_nonce);
    assert_eq!(predictor.persistent_last(), before_persistent);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one transport qualification covers AuthenticatedPredictionClient full/delta/up-to-date/resync, timeout retry, crafted replay/tamper/wrong-key/wrong-nonce/stale-ack/duplicate rejection, synchronize_authenticated and reconnect"
)]
fn keyed_prediction_faults_and_reconnect_over_real_tcp() {
    let started = Instant::now();
    let deadline = started + Duration::from_secs(15);
    let dir = TempDir::new("keyed-prediction");
    let nonce_path = dir.path().join("server.auth.nonce");
    let watermark_path = dir.path().join("client.auth.watermark");
    let key = ReplicationKey::from_bytes([0x6d; 32]);
    let other = ReplicationKey::from_bytes([0x6e; 32]);
    let block_size = 5_u64;
    let mut server = QualificationServer::start(ServerConfig::keyed(
        4,
        key.clone(),
        nonce_path.clone(),
        block_size,
    ));
    let registry = ComponentRegistry::default();
    let mut proxy = FaultProxy::start(server.addr(), FaultConfig::lossy(0x57A1_0004));
    let mut tally = PredictionTally::default();
    for tick in 7..=10 {
        server.publish(scene_snapshot(0, tick));
    }
    server.set_applied(1, 10);
    let mut predictor =
        AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &watermark_path)
            .expect("prediction client persistent watermark");

    drive_prediction_state(
        proxy.addr(),
        &mut predictor,
        &registry,
        (10, (1, 10)),
        false,
        &mut tally,
        deadline,
    );
    let expected10 = scene_snapshot(0, 10);
    assert_eq!(
        predictor.confirmed_state(),
        Some((expected10.tick, expected10.state_crc32c))
    );

    // New tick/ack: delta from tick 10 to tick 11.
    server.publish(scene_snapshot(0, 11));
    server.set_applied(2, 11);
    let deltas_before = tally.delta;
    drive_prediction_state(
        proxy.addr(),
        &mut predictor,
        &registry,
        (11, (2, 11)),
        false,
        &mut tally,
        deadline,
    );
    assert_eq!(
        predictor.confirmed_state(),
        Some((11, scene_snapshot(0, 11).state_crc32c))
    );
    assert!(
        tally.delta > deltas_before,
        "prediction tick 10 -> 11 must be a delta: {tally:?}"
    );

    // Steady-state up-to-date at tick 11 / ack (2, 11).
    drive_prediction_state(
        proxy.addr(),
        &mut predictor,
        &registry,
        (11, (2, 11)),
        true,
        &mut tally,
        deadline,
    );
    assert!(
        tally.uptodate > 0,
        "prediction steady-state request must receive up-to-date: {tally:?}"
    );

    // Evict tick 11 from server history: stale prediction baseline resyncs full.
    for tick in 12..=15 {
        server.publish(scene_snapshot(0, tick));
    }
    server.set_applied(3, 15);
    let fulls_before = tally.full;
    drive_prediction_state(
        proxy.addr(),
        &mut predictor,
        &registry,
        (15, (3, 15)),
        false,
        &mut tally,
        deadline,
    );
    let latest15 = scene_snapshot(0, 15);
    assert_eq!(
        predictor.confirmed_state(),
        Some((latest15.tick, latest15.state_crc32c))
    );
    assert_eq!(predictor.applied_input(), (3, 15));
    assert!(
        tally.full > fulls_before,
        "evicted prediction baseline must full-resync: {tally:?}"
    );
    assert!(tally.full > 0 && tally.delta > 0 && tally.uptodate > 0);
    assert!(
        tally.rejected > 0,
        "lossy/duplicated prediction frames must include rejected replay/stale frames: {tally:?}"
    );
    assert!(
        tally.timeouts > 0,
        "the injected first-reply stall must time out and retry: {tally:?}"
    );
    assert!(
        tally.nonces.windows(2).all(|pair| pair[0] < pair[1]),
        "accepted prediction nonces must strictly increase: {:?}",
        tally.nonces
    );
    assert!(
        tally.state_ticks.windows(2).all(|pair| pair[0] <= pair[1]),
        "accepted prediction state ticks must be monotonic: {:?}",
        tally.state_ticks
    );
    assert!(tally.acks.windows(2).all(|pair| {
        pair[0].0 < pair[1].0 || (pair[0].0 == pair[1].0 && pair[0].1 == pair[1].1)
    }));
    let prediction_last = predictor.last_nonce().expect("prediction frames accepted");
    assert_eq!(predictor.persistent_last(), Some(prediction_last));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(prediction_last)
    );
    let old_prediction_frame = tally.raw_accepted[0].clone();

    let proxy_stats = proxy.shutdown();
    assert!(
        proxy_stats.lost_requests + proxy_stats.lost_replies > 0,
        "{proxy_stats:?}"
    );
    assert!(proxy_stats.duplicated_replies > 0, "{proxy_stats:?}");
    assert!(proxy_stats.stalls >= 1, "{proxy_stats:?}");
    assert!(proxy_stats.max_reply_depth <= 8, "{proxy_stats:?}");
    assert_eq!(proxy_stats.active_connections, 0, "{proxy_stats:?}");

    let mut clean = FaultProxy::start(server.addr(), FaultConfig::clean(0x57A1_00C3));

    // Replay old accepted prediction frame.
    assert_prediction_crafted_rejected(
        &mut predictor,
        &server,
        clean.addr(),
        &registry,
        old_prediction_frame.clone(),
        "replay",
    );

    let current_ack = predictor.applied_input();
    let current_tick = predictor.state_tick().expect("prediction state tick");
    let current_up_to_date = PredictionUpdate {
        applied_sequence: current_ack.0,
        applied_tick: current_ack.1,
        state_tick: current_tick,
        update: SnapshotUpdate::UpToDate,
    };

    // Tampered prediction tag with a fresh server nonce.
    let mut tampered = prediction_signed_frame(&key, server.allocate_nonce(), &current_up_to_date);
    tampered[AUTHENTICATED_PREDICTION_HEADER.len() + 24 + 8] ^= 0x80;
    assert_prediction_crafted_rejected(
        &mut predictor,
        &server,
        clean.addr(),
        &registry,
        tampered,
        "authentication",
    );

    // Wrong key with a fresh server nonce.
    let wrong_key = prediction_signed_frame(&other, server.allocate_nonce(), &current_up_to_date);
    assert_prediction_crafted_rejected(
        &mut predictor,
        &server,
        clean.addr(),
        &registry,
        wrong_key,
        "authentication",
    );

    // Valid tag but replayed/older nonce.
    let wrong_nonce = prediction_signed_frame(&key, prediction_last, &current_up_to_date);
    assert_prediction_crafted_rejected(
        &mut predictor,
        &server,
        clean.addr(),
        &registry,
        wrong_nonce,
        "replay",
    );

    // Fresh tag over an old acknowledgement: rejected by ack monotonicity before
    // state or watermark movement.
    let stale_ack = PredictionUpdate {
        applied_sequence: 2,
        applied_tick: 11,
        state_tick: current_tick,
        update: SnapshotUpdate::UpToDate,
    };
    let stale_ack_frame = prediction_signed_frame(&key, server.allocate_nonce(), &stale_ack);
    assert_prediction_crafted_rejected(
        &mut predictor,
        &server,
        clean.addr(),
        &registry,
        stale_ack_frame,
        "stale prediction reply",
    );

    // Divergent full for the confirmed prediction tick.
    let divergent = PredictionUpdate {
        applied_sequence: current_ack.0,
        applied_tick: current_ack.1,
        state_tick: current_tick,
        update: owned_full(scene_snapshot(1, current_tick)),
    };
    let divergent_frame = prediction_signed_frame(&key, server.allocate_nonce(), &divergent);
    assert_prediction_crafted_rejected(
        &mut predictor,
        &server,
        clean.addr(),
        &registry,
        divergent_frame,
        "authoritative state changed within a confirmed tick",
    );

    // Duplicate signed prediction frames: first accepted (watermark advances),
    // second rejected as replay without changing state/ack.
    let duplicate_nonce = server.allocate_nonce();
    let duplicate_frame = prediction_signed_frame(&key, duplicate_nonce, &current_up_to_date);
    let mut duplicate_batch = duplicate_frame.clone();
    duplicate_batch.extend_from_slice(&duplicate_frame);
    let frames = crafted_exchange(&server, clean.addr(), duplicate_batch);
    assert_eq!(
        frames.len(),
        2,
        "both duplicated prediction frames observed"
    );
    let before_state = predictor.confirmed_state();
    let mut first_reader = frames[0].as_slice();
    predictor
        .accept_frame(&mut first_reader, MAX_BYTES, &registry, 8)
        .expect("first duplicated prediction frame must be accepted");
    assert_eq!(predictor.confirmed_state(), before_state);
    assert_eq!(predictor.applied_input(), (3, 15));
    assert_eq!(predictor.last_nonce(), Some(duplicate_nonce));
    assert_eq!(predictor.persistent_last(), Some(duplicate_nonce));
    let mut second_reader = frames[1].as_slice();
    let error = predictor
        .accept_frame(&mut second_reader, MAX_BYTES, &registry, 8)
        .expect_err("duplicate prediction replay must be rejected");
    assert!(
        error.to_string().to_ascii_lowercase().contains("replay"),
        "{error}"
    );
    assert_eq!(predictor.confirmed_state(), before_state);
    assert_eq!(predictor.applied_input(), (3, 15));
    assert_eq!(predictor.persistent_last(), Some(duplicate_nonce));

    // `synchronize_authenticated` convenience over a real TCP stream: publish
    // tick 16 and advance applied ack to (4, 16).
    server.publish(scene_snapshot(0, 16));
    server.set_applied(4, 16);
    let mut stream = connect_stream(clean.addr(), REPLY_TIMEOUT).expect("connect prediction sync");
    let scene = predictor
        .synchronize_authenticated(&mut stream, &registry, 8, MAX_BYTES)
        .expect("synchronize_authenticated over TCP")
        .expect("tick 16 delta scene");
    let expected16 = scene_snapshot(0, 16);
    assert_eq!(
        predictor.confirmed_state(),
        Some((expected16.tick, expected16.state_crc32c))
    );
    assert_eq!(predictor.applied_input(), (4, 16));
    assert_eq!(predictor.applied_input(), server.applied());
    let server_latest = server.latest_snapshot();
    assert_eq!(
        predictor.confirmed_state(),
        Some((server_latest.tick, server_latest.state_crc32c))
    );
    assert_eq!(
        predictor.baseline(),
        SnapshotBaseline::Confirmed {
            tick: expected16.tick,
            state_crc32c: expected16.state_crc32c,
        }
    );
    assert!(scene.resolve(&ObjectId("player".into())).is_some());
    let after_sync_nonce = predictor.last_nonce().expect("sync nonce");
    assert!(after_sync_nonce > duplicate_nonce);
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(after_sync_nonce)
    );

    // Reconnect: reload persistent watermark in a fresh prediction client; old
    // frames replay-reject, then a fresh full sync continues above the watermark.
    let mut reconnected =
        AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &watermark_path)
            .expect("reconnected prediction client");
    assert_eq!(reconnected.last_nonce(), Some(after_sync_nonce));
    assert_eq!(reconnected.persistent_last(), Some(after_sync_nonce));
    assert_eq!(reconnected.baseline(), SnapshotBaseline::Full);
    let fs = crafted_exchange(&server, clean.addr(), old_prediction_frame.clone());
    assert_eq!(fs.len(), 1);
    let mut replay_reader = fs[0].as_slice();
    let error = reconnected
        .accept_frame(&mut replay_reader, MAX_BYTES, &registry, 8)
        .expect_err("old prediction frame must replay-reject after reconnect");
    assert!(
        error.to_string().to_ascii_lowercase().contains("replay"),
        "{error}"
    );
    assert_eq!(reconnected.persistent_last(), Some(after_sync_nonce));
    assert_eq!(reconnected.confirmed_state(), None);

    server.publish(scene_snapshot(0, 17));
    server.set_applied(5, 17);
    let mut stream = connect_stream(clean.addr(), REPLY_TIMEOUT).expect("connect reconnect sync");
    let scene = reconnected
        .synchronize_authenticated(&mut stream, &registry, 8, MAX_BYTES)
        .expect("reconnected synchronize_authenticated")
        .expect("tick 17 full scene");
    let expected17 = scene_snapshot(0, 17);
    assert_eq!(
        reconnected.confirmed_state(),
        Some((expected17.tick, expected17.state_crc32c))
    );
    assert_eq!(reconnected.applied_input(), (5, 17));
    assert_eq!(reconnected.applied_input(), server.applied());
    let server_latest = server.latest_snapshot();
    assert_eq!(
        reconnected.confirmed_state(),
        Some((server_latest.tick, server_latest.state_crc32c))
    );
    assert!(reconnected.last_nonce().unwrap() > after_sync_nonce);
    assert_eq!(reconnected.persistent_last(), reconnected.last_nonce());
    assert_eq!(
        persistent_last(&watermark_path, &key),
        reconnected.last_nonce()
    );
    assert!(scene.resolve(&ObjectId("player".into())).is_some());

    let clean_stats = clean.shutdown();
    let server_stats = server.shutdown();
    assert_eq!(clean_stats.active_connections, 0, "{clean_stats:?}");
    assert_eq!(server_stats.active_connections, 0, "{server_stats:?}");
    assert_eq!(server_stats.request_errors, 0, "{server_stats:?}");
    assert!(server_stats.prediction_replies > 0, "{server_stats:?}");
    assert!(server_stats.crafted_replies >= 7, "{server_stats:?}");
    let nonces = server.generated_nonces();
    assert!(
        nonces.windows(2).all(|pair| pair[0] < pair[1]),
        "server nonces must be strictly monotonic: {nonces:?}"
    );
    assert!(
        nonces.len() > usize::try_from(block_size).unwrap(),
        "faults/crafted replies must roll the server nonce block: {nonces:?}"
    );
    assert!(nonces.last().copied().unwrap() >= reconnected.last_nonce().unwrap());
    assert_server_nonce_block_covers(&nonce_path, &key, *nonces.last().unwrap());
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(15),
        "bounded wall clock: {elapsed:?}"
    );
    eprintln!(
        "keyed prediction TCP: attempts={} retries={} full={} delta={} uptime={} rejected={} timeouts={} proxy_lost={} dup={} stall={} server_nonces={} elapsed={:?}",
        tally.attempts,
        tally.retries,
        tally.full,
        tally.delta,
        tally.uptodate,
        tally.rejected,
        tally.timeouts,
        proxy_stats.lost_requests + proxy_stats.lost_replies,
        proxy_stats.duplicated_replies,
        proxy_stats.stalls,
        nonces.len(),
        elapsed
    );
}

// ---------------------------------------------------------------------------
// Keyed character/checkpoint record qualification over real TCP
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct RecordReceipt {
    kind: AuthenticatedRecordKind,
    nonce: u64,
    sequence: u64,
    state_tick: u64,
    applied_tick: u64,
    raw: Vec<u8>,
    payload: Vec<u8>,
}

struct RecordReceiver {
    key: ReplicationKey,
    watermark: NonceWatermark,
    persistent: PersistentWatermark,
    accepted: Vec<RecordReceipt>,
    rejected: Vec<String>,
}

impl RecordReceiver {
    fn with_persistent(path: &Path, key: ReplicationKey) -> Self {
        let persistent = PersistentWatermark::load(path, &key).expect("load record watermark");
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

    fn persistent_last(&self) -> Option<u64> {
        self.persistent.last()
    }

    fn accepted_of(&self, kind: AuthenticatedRecordKind) -> usize {
        self.accepted
            .iter()
            .filter(|receipt| receipt.kind == kind)
            .count()
    }

    fn accept(
        &mut self,
        kind: AuthenticatedRecordKind,
        bytes: &[u8],
    ) -> Result<RecordReceipt, String> {
        let mut reader = bytes;
        let record = read_authenticated_record(&mut reader, kind, MAX_BYTES)
            .map_err(|error| self.reject(format!("decode {kind:?}: {error}")))?;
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
            || self
                .persistent
                .last()
                .is_some_and(|last| record.nonce <= last)
        {
            return Err(self.reject(format!(
                "replay {kind:?} nonce {} (watermark {:?})",
                record.nonce,
                self.persistent.last()
            )));
        }
        // Persist before committing the in-memory watermark; failed writes leave
        // both watermarks and accepted state unchanged.
        if let Err(error) = self.persistent.accept(record.nonce) {
            return Err(self.reject(format!("persistent watermark: {error}")));
        }
        if let Err(error) = self.watermark.accept(record.nonce) {
            return Err(self.reject(format!("watermark: {error}")));
        }
        let receipt = RecordReceipt {
            kind,
            nonce: record.nonce,
            sequence,
            state_tick,
            applied_tick,
            raw: bytes.to_vec(),
            payload,
        };
        self.accepted.push(receipt.clone());
        Ok(receipt)
    }
}

fn validate_record_family(
    kind: AuthenticatedRecordKind,
    prefix: &[u8],
    payload: &[u8],
) -> Result<(u64, u64, u64, Vec<u8>), String> {
    match kind {
        AuthenticatedRecordKind::Character => {
            if prefix.len() != 16 {
                return Err("character prefix length".into());
            }
            let sequence = u64::from_be_bytes(prefix[..8].try_into().expect("character sequence"));
            let applied_tick =
                u64::from_be_bytes(prefix[8..16].try_into().expect("character applied tick"));
            if payload.len() != 28 || !payload.starts_with(b"VXC1") {
                return Err("malformed character payload".into());
            }
            let state_tick = u64::from_be_bytes(payload[4..12].try_into().expect("character tick"));
            let body_sequence =
                u64::from_be_bytes(payload[12..20].try_into().expect("character seq"));
            let body_applied =
                u64::from_be_bytes(payload[20..28].try_into().expect("character applied"));
            if body_sequence != sequence
                || body_applied != applied_tick
                || applied_tick > state_tick
                || (sequence == 0) != (applied_tick == 0)
            {
                return Err("inconsistent character prefix/body ticks".into());
            }
            Ok((sequence, state_tick, applied_tick, payload.to_vec()))
        }
        AuthenticatedRecordKind::Checkpoint => {
            if prefix.len() != 24 {
                return Err("checkpoint prefix length".into());
            }
            let tick = u64::from_be_bytes(prefix[..8].try_into().expect("checkpoint tick"));
            let sequence =
                u64::from_be_bytes(prefix[8..16].try_into().expect("checkpoint sequence"));
            let applied_tick =
                u64::from_be_bytes(prefix[16..24].try_into().expect("checkpoint applied"));
            if payload.len() != 21 || !payload.starts_with(b"VXSL\x01") {
                return Err("malformed checkpoint payload".into());
            }
            let body_tick = u64::from_be_bytes(payload[5..13].try_into().expect("checkpoint body"));
            let body_sequence =
                u64::from_be_bytes(payload[13..21].try_into().expect("checkpoint body seq"));
            if body_tick != tick
                || body_sequence != sequence
                || applied_tick > tick
                || (sequence == 0) != (applied_tick == 0)
            {
                return Err("inconsistent checkpoint prefix/body ticks".into());
            }
            Ok((sequence, tick, applied_tick, payload.to_vec()))
        }
        _ => Err("unexpected record kind".into()),
    }
}

struct RecordRound {
    accepted: Vec<RecordReceipt>,
    rejected: usize,
    read_error: Option<String>,
}

#[derive(Default, Debug)]
struct RecordTally {
    attempts: usize,
    retries: usize,
    rejected: usize,
    read_errors: usize,
    timeouts: usize,
}

fn record_round(
    address: SocketAddr,
    receiver: &mut RecordReceiver,
    kind: AuthenticatedRecordKind,
    request: [u8; 5],
    timeout: Duration,
) -> RecordRound {
    let mut round = RecordRound {
        accepted: Vec::new(),
        rejected: 0,
        read_error: None,
    };
    let mut stream = match connect_stream(address, timeout) {
        Ok(stream) => stream,
        Err(error) => {
            round.read_error = Some(format!("connect {error}"));
            return round;
        }
    };
    if let Err(error) = write_request_frame(&mut stream, &request) {
        round.read_error = Some(format!("write {error}"));
        return round;
    }
    let (frames, read_error) = read_frames_until_drain(&mut stream, timeout, DRAIN_TIMEOUT);
    for raw in frames {
        match receiver.accept(kind, &raw) {
            Ok(receipt) => round.accepted.push(receipt),
            Err(_) => round.rejected += 1,
        }
    }
    round.read_error = read_error;
    round
}

fn drive_records(
    address: SocketAddr,
    receiver: &mut RecordReceiver,
    kind: AuthenticatedRecordKind,
    request: [u8; 5],
    target: usize,
    tally: &mut RecordTally,
    deadline: Instant,
) {
    while receiver.accepted_of(kind) < target {
        assert!(
            tally.attempts < MAX_ATTEMPTS && Instant::now() < deadline,
            "records did not converge: kind={kind:?} accepted={} target={target} tally={tally:?} rejected={:?}",
            receiver.accepted_of(kind),
            receiver.rejected
        );
        let round = record_round(address, receiver, kind, request, CLIENT_TIMEOUT);
        tally.attempts += 1;
        if round.accepted.is_empty() {
            tally.retries += 1;
        }
        tally.rejected += round.rejected;
        if let Some(error) = &round.read_error
            && round.accepted.is_empty()
        {
            tally.read_errors += 1;
            if error.contains("TimedOut") || error.contains("WouldBlock") {
                tally.timeouts += 1;
            }
        }
    }
}

fn signed_record_frame(
    key: &ReplicationKey,
    kind: AuthenticatedRecordKind,
    nonce: u64,
    prefix: &[u8],
    payload: &[u8],
) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_authenticated_record(&mut bytes, kind, prefix, nonce, payload, key, MAX_BYTES)
        .expect("write signed record frame");
    bytes
}

fn assert_record_crafted_rejected(
    receiver: &mut RecordReceiver,
    server: &QualificationServer,
    proxy_addr: SocketAddr,
    kind: AuthenticatedRecordKind,
    batch: Vec<u8>,
    expected_error: &str,
) {
    let before_count = receiver.accepted.len();
    let before_nonce = receiver.persistent_last();
    let frames = crafted_exchange(server, proxy_addr, batch);
    assert_eq!(frames.len(), 1, "one crafted record frame expected");
    let error = receiver
        .accept(kind, &frames[0])
        .expect_err("crafted record frame must be rejected");
    assert!(
        error.to_lowercase().contains(expected_error),
        "unexpected crafted record rejection: {error}"
    );
    assert_eq!(receiver.accepted.len(), before_count);
    assert_eq!(receiver.persistent_last(), before_nonce);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one transport qualification covers both record families, lossy/duplicating proxy, crafted replay/tamper/wrong-key/wrong-nonce/duplicate rejection, reconnect, pair reordering and shared persistent watermark"
)]
fn keyed_character_checkpoint_and_reorder_over_real_tcp() {
    let started = Instant::now();
    let deadline = started + Duration::from_secs(15);
    let dir = TempDir::new("keyed-records");
    let nonce_path = dir.path().join("server.auth.nonce");
    let watermark_path = dir.path().join("client.auth.watermark");
    let key = ReplicationKey::from_bytes([0x6f; 32]);
    let other = ReplicationKey::from_bytes([0x70; 32]);
    let block_size = 5_u64;
    let mut server = QualificationServer::start(ServerConfig::keyed(
        4,
        key.clone(),
        nonce_path.clone(),
        block_size,
    ));
    server.publish(scene_snapshot(0, 3));
    let mut proxy = FaultProxy::start(server.addr(), FaultConfig::lossy(0x57A1_0005));
    let mut receiver = RecordReceiver::with_persistent(&watermark_path, key.clone());
    let mut tally = RecordTally::default();

    drive_records(
        proxy.addr(),
        &mut receiver,
        AuthenticatedRecordKind::Character,
        REQUEST_CHARACTER,
        4,
        &mut tally,
        deadline,
    );
    drive_records(
        proxy.addr(),
        &mut receiver,
        AuthenticatedRecordKind::Checkpoint,
        REQUEST_CHECKPOINT,
        3,
        &mut tally,
        deadline,
    );
    assert_eq!(receiver.accepted_of(AuthenticatedRecordKind::Character), 4);
    assert_eq!(receiver.accepted_of(AuthenticatedRecordKind::Checkpoint), 3);
    let server_state_tick = server.latest_snapshot().tick;
    assert_eq!(server_state_tick, 3);
    for receipt in &receiver.accepted {
        assert_eq!(receipt.state_tick, server_state_tick);
        assert_eq!(receipt.applied_tick, server_state_tick);
        assert!(!receipt.payload.is_empty());
    }
    assert!(
        tally.rejected > 0,
        "lossy/duplicated record replies must include rejected replay frames: {tally:?}"
    );
    assert!(
        tally.timeouts > 0,
        "the injected first-reply stall must time out and retry: {tally:?}"
    );
    assert!(
        receiver
            .accepted
            .windows(2)
            .all(|pair| pair[0].nonce < pair[1].nonce),
        "accepted record nonces must strictly increase"
    );
    for kind in [
        AuthenticatedRecordKind::Character,
        AuthenticatedRecordKind::Checkpoint,
    ] {
        let sequences: Vec<u64> = receiver
            .accepted
            .iter()
            .filter(|receipt| receipt.kind == kind)
            .map(|receipt| receipt.sequence)
            .collect();
        assert!(
            sequences.windows(2).all(|pair| pair[0] < pair[1]),
            "{kind:?} accepted sequences must increase: {sequences:?}"
        );
    }
    let records_last = receiver.accepted.last().unwrap().nonce;
    assert_eq!(receiver.persistent_last(), Some(records_last));
    assert_eq!(persistent_last(&watermark_path, &key), Some(records_last));
    let old_character_frame = receiver
        .accepted
        .iter()
        .find(|receipt| receipt.kind == AuthenticatedRecordKind::Character)
        .map(|receipt| receipt.raw.clone())
        .expect("character receipt captured");

    let proxy_stats = proxy.shutdown();
    assert!(
        proxy_stats.lost_requests + proxy_stats.lost_replies > 0,
        "{proxy_stats:?}"
    );
    assert!(proxy_stats.duplicated_replies > 0, "{proxy_stats:?}");
    assert!(proxy_stats.stalls >= 1, "{proxy_stats:?}");
    assert!(proxy_stats.max_reply_depth <= 8, "{proxy_stats:?}");
    assert_eq!(proxy_stats.active_connections, 0, "{proxy_stats:?}");

    let mut clean = FaultProxy::start(server.addr(), FaultConfig::clean(0x57A1_00C4));

    // Replay captured character record through the clean proxy.
    assert_record_crafted_rejected(
        &mut receiver,
        &server,
        clean.addr(),
        AuthenticatedRecordKind::Character,
        old_character_frame.clone(),
        "replay",
    );

    // Tampered tag on a fresh character record.
    let (_, _, prefix, payload) = server.record_parts(AuthenticatedRecordKind::Character);
    let mut tampered = signed_record_frame(
        &key,
        AuthenticatedRecordKind::Character,
        server.allocate_nonce(),
        &prefix,
        &payload,
    );
    tampered[AUTHENTICATED_HEADER.len() + 16 + 8] ^= 0x80;
    assert_record_crafted_rejected(
        &mut receiver,
        &server,
        clean.addr(),
        AuthenticatedRecordKind::Character,
        tampered,
        "tag/domain mismatch",
    );

    // Wrong key on a fresh checkpoint record.
    let (_, _, prefix, payload) = server.record_parts(AuthenticatedRecordKind::Checkpoint);
    let wrong_key = signed_record_frame(
        &other,
        AuthenticatedRecordKind::Checkpoint,
        server.allocate_nonce(),
        &prefix,
        &payload,
    );
    assert_record_crafted_rejected(
        &mut receiver,
        &server,
        clean.addr(),
        AuthenticatedRecordKind::Checkpoint,
        wrong_key,
        "tag/domain mismatch",
    );

    // Valid tag over an already accepted (replayed) nonce.
    let (_, _, prefix, payload) = server.record_parts(AuthenticatedRecordKind::Character);
    let wrong_nonce = signed_record_frame(
        &key,
        AuthenticatedRecordKind::Character,
        records_last,
        &prefix,
        &payload,
    );
    assert_record_crafted_rejected(
        &mut receiver,
        &server,
        clean.addr(),
        AuthenticatedRecordKind::Character,
        wrong_nonce,
        "replay",
    );

    // Duplicate signed checkpoint frames: first accepted, duplicate rejected.
    let (_, _, prefix, payload) = server.record_parts(AuthenticatedRecordKind::Checkpoint);
    let duplicate_nonce = server.allocate_nonce();
    let duplicate_frame = signed_record_frame(
        &key,
        AuthenticatedRecordKind::Checkpoint,
        duplicate_nonce,
        &prefix,
        &payload,
    );
    let mut duplicate_batch = duplicate_frame.clone();
    duplicate_batch.extend_from_slice(&duplicate_frame);
    let frames = crafted_exchange(&server, clean.addr(), duplicate_batch);
    assert_eq!(frames.len(), 2, "both duplicated record frames observed");
    let accepted_count = receiver.accepted.len();
    receiver
        .accept(AuthenticatedRecordKind::Checkpoint, &frames[0])
        .expect("first duplicated record must be accepted");
    assert_eq!(receiver.accepted.len(), accepted_count + 1);
    assert_eq!(receiver.persistent_last(), Some(duplicate_nonce));
    let error = receiver
        .accept(AuthenticatedRecordKind::Checkpoint, &frames[1])
        .expect_err("duplicate record replay must be rejected");
    assert!(error.to_lowercase().contains("replay"), "{error}");
    assert_eq!(receiver.accepted.len(), accepted_count + 1);
    assert_eq!(receiver.persistent_last(), Some(duplicate_nonce));
    let last_after_duplicate = duplicate_nonce;

    // Reconnect receiver: persistent watermark reload rejects old frames; a new
    // fresh record continues above the persisted high-water.
    let mut reconnected = RecordReceiver::with_persistent(&watermark_path, key.clone());
    assert_eq!(reconnected.persistent_last(), Some(last_after_duplicate));
    let replay_frames = crafted_exchange(&server, clean.addr(), old_character_frame.clone());
    assert_eq!(replay_frames.len(), 1);
    let error = reconnected
        .accept(AuthenticatedRecordKind::Character, &replay_frames[0])
        .expect_err("old record must replay-reject after reconnect");
    assert!(error.to_lowercase().contains("replay"), "{error}");
    assert_eq!(reconnected.persistent_last(), Some(last_after_duplicate));

    let mut stream = connect_stream(clean.addr(), REPLY_TIMEOUT).expect("connect record reconnect");
    write_request_frame(&mut stream, &REQUEST_CHARACTER)
        .expect("write reconnect character request");
    let (frames, _) = read_frames_until_drain(&mut stream, REPLY_TIMEOUT, DRAIN_TIMEOUT);
    assert!(!frames.is_empty());
    for frame in frames {
        let _ = reconnected.accept(AuthenticatedRecordKind::Character, &frame);
    }
    let reconnect_last = reconnected
        .accepted
        .last()
        .expect("reconnect record accepted")
        .nonce;
    assert!(reconnect_last > last_after_duplicate);
    assert_eq!(reconnected.persistent_last(), Some(reconnect_last));
    assert_eq!(persistent_last(&watermark_path, &key), Some(reconnect_last));

    // Reordered signed character records: pipeline two requests; the proxy
    // holds the first reply and delivers the second (higher nonce/sequence)
    // first, then the older reply which must be replay-rejected.
    let mut reorder_proxy = FaultProxy::start(server.addr(), FaultConfig::reorder(0x57A1_00D5));
    let mut stream = connect_stream(reorder_proxy.addr(), REPLY_TIMEOUT).expect("connect reorder");
    let mut pipelined = Vec::new();
    pipelined.extend_from_slice(&REQUEST_CHARACTER);
    pipelined.extend_from_slice(&REQUEST_CHARACTER);
    write_request_frame(&mut stream, &pipelined).expect("write pipelined character requests");
    let first_raw = read_raw_reply_frame(&mut stream).expect("first reordered record");
    let second_raw = read_raw_reply_frame(&mut stream).expect("second reordered record");
    let first_record = read_authenticated_record(
        &mut first_raw.as_slice(),
        AuthenticatedRecordKind::Character,
        MAX_BYTES,
    )
    .expect("decode first reordered record");
    let second_record = read_authenticated_record(
        &mut second_raw.as_slice(),
        AuthenticatedRecordKind::Character,
        MAX_BYTES,
    )
    .expect("decode second reordered record");
    assert!(
        first_record.nonce > second_record.nonce,
        "proxy must deliver higher-nonce record first: {} vs {}",
        first_record.nonce,
        second_record.nonce
    );
    let first_sequence = u64::from_be_bytes(first_record.prefix[..8].try_into().expect("sequence"));
    let second_sequence =
        u64::from_be_bytes(second_record.prefix[..8].try_into().expect("sequence"));
    assert!(first_sequence > second_sequence);
    let accepted_before_reorder = reconnected.accepted.len();
    let high = reconnected
        .accept(AuthenticatedRecordKind::Character, &first_raw)
        .expect("higher-nonce reordered record accepted");
    assert_eq!(high.sequence, first_sequence);
    let error = reconnected
        .accept(AuthenticatedRecordKind::Character, &second_raw)
        .expect_err("older reordered record must replay-reject");
    assert!(error.to_lowercase().contains("replay"), "{error}");
    assert_eq!(reconnected.accepted.len(), accepted_before_reorder + 1);
    assert_eq!(reconnected.persistent_last(), Some(first_record.nonce));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(first_record.nonce)
    );
    let reorder_stats = reorder_proxy.shutdown();
    assert!(reorder_stats.reordered_replies >= 1, "{reorder_stats:?}");
    assert_eq!(reorder_stats.active_connections, 0, "{reorder_stats:?}");

    let clean_stats = clean.shutdown();
    let server_stats = server.shutdown();
    assert_eq!(clean_stats.active_connections, 0, "{clean_stats:?}");
    assert_eq!(server_stats.active_connections, 0, "{server_stats:?}");
    assert_eq!(server_stats.request_errors, 0, "{server_stats:?}");
    assert!(server_stats.character_replies >= 8, "{server_stats:?}");
    assert!(server_stats.checkpoint_replies >= 4, "{server_stats:?}");
    assert!(server_stats.crafted_replies >= 6, "{server_stats:?}");
    let nonces = server.generated_nonces();
    assert!(
        nonces.windows(2).all(|pair| pair[0] < pair[1]),
        "server nonces must be strictly monotonic: {nonces:?}"
    );
    assert!(
        nonces.len() > usize::try_from(block_size).unwrap(),
        "faults/crafted replies must roll the server nonce block: {nonces:?}"
    );
    assert!(nonces.last().copied().unwrap() >= first_record.nonce);
    assert_server_nonce_block_covers(&nonce_path, &key, *nonces.last().unwrap());
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(15),
        "bounded wall clock: {elapsed:?}"
    );
    eprintln!(
        "keyed records TCP: attempts={} retries={} rejected={} timeouts={} char={} checkpoint={} proxy_lost={} dup={} stall={} reordered={} server_nonces={} elapsed={:?}",
        tally.attempts,
        tally.retries,
        tally.rejected,
        tally.timeouts,
        receiver.accepted_of(AuthenticatedRecordKind::Character),
        receiver.accepted_of(AuthenticatedRecordKind::Checkpoint),
        proxy_stats.lost_requests + proxy_stats.lost_replies,
        proxy_stats.duplicated_replies,
        proxy_stats.stalls,
        reorder_stats.reordered_replies,
        nonces.len(),
        elapsed
    );
}

// ---------------------------------------------------------------------------
// Pair-reordered replies and bounded queue overflow through the TCP proxy
// ---------------------------------------------------------------------------

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one transport semantics test proves signed snapshot/prediction pair reordering, bounded queue drops, follow-up convergence and clean shutdown"
)]
fn tcp_proxy_reordered_and_bounded_queue_semantics() {
    let started = Instant::now();
    let deadline = started + Duration::from_secs(15);
    let dir = TempDir::new("reorder-queue");
    let nonce_path = dir.path().join("server.auth.nonce");
    let watermark_path = dir.path().join("client.auth.watermark");
    let key = ReplicationKey::from_bytes([0x71; 32]);
    let block_size = 5_u64;
    let mut server = QualificationServer::start(ServerConfig::keyed(
        4,
        key.clone(),
        nonce_path.clone(),
        block_size,
    ));
    server.publish(scene_snapshot(0, 3));
    let latest = scene_snapshot(0, 3);
    let registry = ComponentRegistry::default();

    // --- Reordered signed snapshot replies: two pipelined requests, second
    // reply delivered first, older reply replay-rejected. ---------------------
    let mut reorder_proxy = FaultProxy::start(server.addr(), FaultConfig::reorder(0x57A1_0006));
    let mut snapshot_session = SnapshotSession::with_persistent(&watermark_path, key.clone());
    let mut stream =
        connect_stream(reorder_proxy.addr(), REPLY_TIMEOUT).expect("connect reorder snapshot");
    let mut snapshot_requests = Vec::new();
    for _ in 0..2 {
        snapshot_session
            .client
            .request()
            .write_request(&mut snapshot_requests)
            .expect("encode pipelined snapshot request");
    }
    write_request_frame(&mut stream, &snapshot_requests).expect("write pipelined snapshots");
    let first_raw = read_raw_reply_frame(&mut stream).expect("first reordered snapshot");
    let second_raw = read_raw_reply_frame(&mut stream).expect("second reordered snapshot");
    let first_reply = AuthenticatedReply::read_frame(&mut first_raw.as_slice(), MAX_BYTES)
        .expect("decode first reordered snapshot");
    let second_reply = AuthenticatedReply::read_frame(&mut second_raw.as_slice(), MAX_BYTES)
        .expect("decode second reordered snapshot");
    assert!(
        first_reply.nonce > second_reply.nonce,
        "newer signed snapshot must arrive first: {} vs {}",
        first_reply.nonce,
        second_reply.nonce
    );
    let kind = snapshot_session
        .handle_frame(&first_raw)
        .expect("newer reordered snapshot accepted");
    assert_eq!(kind, SnapshotKind::Full);
    assert_eq!(snapshot_session.confirmed().cloned(), Some(latest.clone()));
    assert_eq!(snapshot_session.persistent_last(), Some(first_reply.nonce));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(first_reply.nonce)
    );
    let error = snapshot_session
        .handle_frame(&second_raw)
        .expect_err("older reordered snapshot must replay-reject");
    assert!(error.to_lowercase().contains("replay"), "{error}");
    assert_eq!(snapshot_session.persistent_last(), Some(first_reply.nonce));
    assert_eq!(snapshot_session.confirmed().cloned(), Some(latest.clone()));
    let _ = stream;

    // --- Reordered signed prediction replies through the same reorder proxy. -
    let mut predictor =
        AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &watermark_path)
            .expect("prediction client for reorder");
    assert_eq!(predictor.persistent_last(), Some(first_reply.nonce));
    let mut stream =
        connect_stream(reorder_proxy.addr(), REPLY_TIMEOUT).expect("connect reorder prediction");
    let mut prediction_requests = Vec::new();
    for _ in 0..2 {
        PredictionUpdate::write_request(predictor.baseline(), &mut prediction_requests)
            .expect("encode pipelined prediction request");
    }
    write_request_frame(&mut stream, &prediction_requests).expect("write pipelined predictions");
    let first_pred_raw = read_raw_reply_frame(&mut stream).expect("first reordered prediction");
    let second_pred_raw = read_raw_reply_frame(&mut stream).expect("second reordered prediction");
    let first_pred =
        AuthenticatedPredictionReply::read_frame(&mut first_pred_raw.as_slice(), MAX_BYTES)
            .expect("decode first reordered prediction");
    let second_pred =
        AuthenticatedPredictionReply::read_frame(&mut second_pred_raw.as_slice(), MAX_BYTES)
            .expect("decode second reordered prediction");
    assert!(
        first_pred.reply.nonce > second_pred.reply.nonce,
        "newer signed prediction must arrive first: {} vs {}",
        first_pred.reply.nonce,
        second_pred.reply.nonce
    );
    let mut first_reader = first_pred_raw.as_slice();
    predictor
        .accept_frame(&mut first_reader, MAX_BYTES, &registry, 8)
        .expect("newer reordered prediction accepted");
    assert_eq!(
        predictor.confirmed_state(),
        Some((latest.tick, latest.state_crc32c))
    );
    assert_eq!(predictor.persistent_last(), Some(first_pred.reply.nonce));
    assert_eq!(
        persistent_last(&watermark_path, &key),
        Some(first_pred.reply.nonce)
    );
    let mut second_reader = second_pred_raw.as_slice();
    let error = predictor
        .accept_frame(&mut second_reader, MAX_BYTES, &registry, 8)
        .expect_err("older reordered prediction must replay-reject");
    assert!(
        error.to_string().to_lowercase().contains("replay"),
        "{error}"
    );
    assert_eq!(predictor.persistent_last(), Some(first_pred.reply.nonce));
    let _ = stream;
    let reorder_stats = reorder_proxy.shutdown();
    assert!(reorder_stats.reordered_replies >= 2, "{reorder_stats:?}");
    assert_eq!(reorder_stats.active_connections, 0, "{reorder_stats:?}");
    assert_eq!(reorder_stats.protocol_errors, 0, "{reorder_stats:?}");

    // --- Bounded queue: five pipelined snapshot requests are answered quickly,
    // but the proxy holds reply delivery for 100 ms with capacity two, so only
    // the first two replies survive while the rest are dropped by queue bound. -
    let mut collect_proxy =
        FaultProxy::start(server.addr(), FaultConfig::collect_queue(0x57A1_0007));
    let mut queued_session = SnapshotSession::with_persistent(&watermark_path, key.clone());
    assert_eq!(
        queued_session.persistent_last(),
        Some(first_pred.reply.nonce)
    );
    let mut stream =
        connect_stream(collect_proxy.addr(), REPLY_TIMEOUT).expect("connect bounded queue");
    let mut queued_requests = Vec::new();
    for _ in 0..5 {
        queued_session
            .client
            .request()
            .write_request(&mut queued_requests)
            .expect("encode queued snapshot request");
    }
    write_request_frame(&mut stream, &queued_requests).expect("write queued snapshot burst");
    let first_queued = read_raw_reply_frame(&mut stream).expect("first bounded-queue reply");
    let second_queued = read_raw_reply_frame(&mut stream).expect("second bounded-queue reply");
    let first_queued_nonce = u64::from_be_bytes(
        first_queued[AUTHENTICATED_HEADER.len()..AUTHENTICATED_HEADER.len() + 8]
            .try_into()
            .expect("queued nonce"),
    );
    let second_queued_nonce = u64::from_be_bytes(
        second_queued[AUTHENTICATED_HEADER.len()..AUTHENTICATED_HEADER.len() + 8]
            .try_into()
            .expect("queued nonce"),
    );
    assert!(second_queued_nonce > first_queued_nonce);
    let kind = queued_session
        .handle_frame(&first_queued)
        .expect("first queued snapshot accepted");
    assert_eq!(kind, SnapshotKind::Full);
    let kind = queued_session
        .handle_frame(&second_queued)
        .expect("second queued snapshot accepted");
    assert_eq!(kind, SnapshotKind::Full);
    assert_eq!(queued_session.confirmed().cloned(), Some(latest.clone()));
    assert_eq!(queued_session.persistent_last(), Some(second_queued_nonce));
    let _ = stream;
    let queue_stats = collect_proxy.shutdown();
    assert_eq!(queue_stats.replies_seen, 5, "{queue_stats:?}");
    assert_eq!(queue_stats.collects, 1, "{queue_stats:?}");
    assert!(
        queue_stats.queue_drops_replies >= 1,
        "bounded queue must drop overflow replies: {queue_stats:?}"
    );
    assert!(
        queue_stats.max_reply_depth <= 2,
        "queue depth must stay bounded: {queue_stats:?}"
    );
    assert_eq!(queue_stats.active_connections, 0, "{queue_stats:?}");
    assert_eq!(queue_stats.protocol_errors, 0, "{queue_stats:?}");

    // Follow-up over a clean proxy confirms convergence after the queue drops:
    // the stale confirmed tick-3 baseline now receives an up-to-date reply.
    let mut clean = FaultProxy::start(server.addr(), FaultConfig::clean(0x57A1_00C8));
    let mut stream = connect_stream(clean.addr(), REPLY_TIMEOUT).expect("connect queue follow-up");
    let mut follow_up = Vec::new();
    queued_session
        .client
        .request()
        .write_request(&mut follow_up)
        .expect("encode follow-up request");
    write_request_frame(&mut stream, &follow_up).expect("write follow-up request");
    let (frames, _) = read_frames_until_drain(&mut stream, REPLY_TIMEOUT, DRAIN_TIMEOUT);
    assert!(!frames.is_empty(), "follow-up reply expected");
    for frame in frames {
        let _ = queued_session.handle_frame(&frame);
    }
    assert_eq!(queued_session.confirmed().cloned(), Some(latest.clone()));
    let final_nonce = queued_session
        .last_accepted_nonce()
        .expect("follow-up accepted");
    assert!(final_nonce > second_queued_nonce);
    assert_eq!(persistent_last(&watermark_path, &key), Some(final_nonce));
    assert_eq!(queued_session.persistent_last(), Some(final_nonce));
    let clean_stats = clean.shutdown();
    assert_eq!(clean_stats.active_connections, 0, "{clean_stats:?}");
    assert_eq!(clean_stats.protocol_errors, 0, "{clean_stats:?}");

    let server_stats = server.shutdown();
    assert_eq!(server_stats.active_connections, 0, "{server_stats:?}");
    assert_eq!(server_stats.request_errors, 0, "{server_stats:?}");
    let nonces = server.generated_nonces();
    assert!(
        nonces.windows(2).all(|pair| pair[0] < pair[1]),
        "server nonces must be strictly monotonic: {nonces:?}"
    );
    assert!(
        nonces.len() > usize::try_from(block_size).unwrap(),
        "pipelined replies must roll the server nonce block: {nonces:?}"
    );
    assert!(nonces.last().copied().unwrap() >= final_nonce);
    assert_server_nonce_block_covers(&nonce_path, &key, *nonces.last().unwrap());
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(90),
        "collect hold must exercise real latency: {elapsed:?}"
    );
    assert!(
        elapsed < deadline.duration_since(started),
        "bounded wall clock: {elapsed:?}"
    );
    eprintln!(
        "reorder/queue TCP: reordered={} queue_seen={} queue_delivered={} queue_drops={} max_queue={} server_nonces={} elapsed={:?}",
        reorder_stats.reordered_replies,
        queue_stats.replies_seen,
        queue_stats.replies_delivered,
        queue_stats.queue_drops_replies,
        queue_stats.max_reply_depth,
        nonces.len(),
        elapsed
    );
}
