#![cfg(not(target_arch = "wasm32"))]
//! Multi-process qualification for durable authenticated replication state.
//!
//! Parent tests spawn the same integration-test executable through
//! `std::env::current_exe()` with `--exact auth_multiprocess_child_worker
//! --nocapture` and a `VOXY_AUTH_CHILD_MODE` environment switch. Each child is a
//! fresh OS process with its own `ServerNonceCounter`, `PersistentWatermark` or
//! `AuthenticatedPredictionClient` instance operating on one shared path.
//! Normal test runs execute the worker once as a no-op.
//!
//! | Test | Processes | Covers |
//! | --- | --- | --- |
//! | [`server_nonce_blocks_are_disjoint_across_processes`] | 4 concurrent children | disjoint contiguous reserved blocks, per-process/global monotonic nonces, persisted high-water, parent follow-up reserve |
//! | [`persistent_watermark_high_water_and_replay_across_processes`] | 4 concurrent + 4 sequential children | concurrent high-water convergence, cross-process replay rejection, monotonic persisted high-water |
//! | [`authenticated_prediction_client_replay_and_reconnect_across_processes`] | 3 sequential children + parent | initial accept, cross-process replay rejection, reconnect with persistent watermark, fresh acceptance above high-water |

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use voxy_scene::{
    AuthenticatedPredictionClient, ComponentRegistry, PersistentWatermark, PredictionUpdate,
    ReplicationKey, SceneDocument, ServerNonceBlock, ServerNonceCounter, SnapshotUpdate,
    TickSnapshot, WatermarkFileError,
};

const MAX_BYTES: usize = 256 * 1024;
const CHILD_PREFIX: &str = "VOXY_CHILD:";
const WORKER_TEST: &str = "auth_multiprocess_child_worker";
const ENV_MODE: &str = "VOXY_AUTH_CHILD_MODE";
const ENV_KEY_SEED: &str = "VOXY_AUTH_CHILD_KEY_SEED";
const ENV_NONCE_PATH: &str = "VOXY_AUTH_CHILD_NONCE_PATH";
const ENV_WATERMARK_PATH: &str = "VOXY_AUTH_CHILD_WATERMARK_PATH";
const ENV_WALL_SEED: &str = "VOXY_AUTH_CHILD_WALL_SEED";
const ENV_BLOCK_SIZE: &str = "VOXY_AUTH_CHILD_BLOCK_SIZE";
const ENV_COUNT: &str = "VOXY_AUTH_CHILD_COUNT";
const ENV_TARGET: &str = "VOXY_AUTH_CHILD_TARGET";
const ENV_OLD_FRAME: &str = "VOXY_AUTH_CHILD_OLD_FRAME";
const ENV_NEW_FRAME: &str = "VOXY_AUTH_CHILD_NEW_FRAME";
const ENV_EXPECT_STATE: &str = "VOXY_AUTH_CHILD_EXPECT_STATE";
const ENV_EXPECT_NONCE: &str = "VOXY_AUTH_CHILD_EXPECT_NONCE";

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "voxy-auth-multiprocess-{label}-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).expect("create multiprocess temp dir");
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

fn key_from_seed(seed: u8) -> ReplicationKey {
    ReplicationKey::from_bytes([seed; 32])
}

fn format_option(value: Option<u64>) -> String {
    value.map_or_else(|| "none".to_string(), |value| value.to_string())
}

fn parse_option(value: &str) -> Option<u64> {
    if value == "none" {
        None
    } else {
        Some(value.parse().expect("u64 child field"))
    }
}

fn parse_u64(map: &BTreeMap<String, String>, key: &str) -> u64 {
    map.get(key)
        .unwrap_or_else(|| panic!("missing child field {key}: {map:?}"))
        .parse()
        .unwrap_or_else(|_| panic!("invalid child field {key}: {map:?}"))
}

fn require_env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("missing child environment variable {name}"))
}

fn require_u64_env(name: &str) -> u64 {
    require_env(name)
        .parse()
        .unwrap_or_else(|_| panic!("invalid u64 environment variable {name}"))
}

fn require_key_seed() -> u8 {
    require_env(ENV_KEY_SEED)
        .parse()
        .expect("valid child key seed")
}

fn child_print(fields: &[(&str, String)]) {
    let rendered: Vec<String> = fields
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    println!("{CHILD_PREFIX}{}", rendered.join(" "));
}

// ---------------------------------------------------------------------------
// Child process worker
// ---------------------------------------------------------------------------

#[test]
fn auth_multiprocess_child_worker() {
    let Ok(mode) = std::env::var(ENV_MODE) else {
        // Normal test runs execute the worker as a no-op; parent tests invoke it
        // with the mode environment variable.
        return;
    };
    match mode.as_str() {
        "nonce" => child_nonce(),
        "watermark" => child_watermark(),
        "prediction_initial" => child_prediction_initial(),
        "prediction_replay" => child_prediction_replay(),
        other => panic!("unknown multiprocess child mode {other}"),
    }
}

fn child_nonce() {
    let path = PathBuf::from(require_env(ENV_NONCE_PATH));
    let key = key_from_seed(require_key_seed());
    let wall_seed = require_u64_env(ENV_WALL_SEED);
    let block_size = require_u64_env(ENV_BLOCK_SIZE);
    let count = require_u64_env(ENV_COUNT);
    let mut counter = ServerNonceCounter::load_or_reserve(&path, &key, wall_seed, block_size)
        .expect("child load_or_reserve nonce counter");
    let mut last_block = counter.reserved_block();
    child_print(&[("block", format!("{}:{}", last_block.base, last_block.end))]);
    for _ in 0..count {
        let nonce = counter.next_nonce().expect("child next_nonce");
        let block = counter.reserved_block();
        if block != last_block {
            child_print(&[("block", format!("{}:{}", block.base, block.end))]);
            last_block = block;
        }
        child_print(&[("nonce", nonce.to_string())]);
    }
}

fn child_watermark() {
    let path = PathBuf::from(require_env(ENV_WATERMARK_PATH));
    let key = key_from_seed(require_key_seed());
    let target = require_u64_env(ENV_TARGET);
    let mut watermark = PersistentWatermark::load(&path, &key).expect("child load watermark");
    match watermark.accept(target) {
        Ok(()) => child_print(&[
            ("target", target.to_string()),
            ("accepted", "1".to_string()),
            ("replay", "0".to_string()),
            ("last", format_option(watermark.last())),
            ("stored", "none".to_string()),
        ]),
        Err(WatermarkFileError::Replay { stored, .. }) => child_print(&[
            ("target", target.to_string()),
            ("accepted", "0".to_string()),
            ("replay", "1".to_string()),
            ("last", format_option(watermark.last())),
            ("stored", format_option(stored)),
        ]),
        Err(error) => panic!("child watermark accept failed unexpectedly: {error}"),
    }
}

fn child_prediction_initial() {
    let path = PathBuf::from(require_env(ENV_WATERMARK_PATH));
    let key = key_from_seed(require_key_seed());
    let old_frame = std::fs::read(require_env(ENV_OLD_FRAME)).expect("read initial frame");
    let registry = ComponentRegistry::default();
    let mut client = AuthenticatedPredictionClient::with_persistent_watermark(key, &path)
        .expect("child persistent prediction client");
    let mut reader = old_frame.as_slice();
    let installed = client
        .accept_frame(&mut reader, MAX_BYTES, &registry, 8)
        .expect("child accept initial prediction frame");
    assert!(installed.is_some(), "initial frame installs a scene");
    child_print(&[
        ("accepted", "1".to_string()),
        ("last", format_option(client.last_nonce())),
        ("persistent", format_option(client.persistent_last())),
        ("state", format_option(client.state_tick())),
    ]);
}

fn child_prediction_replay() {
    let path = PathBuf::from(require_env(ENV_WATERMARK_PATH));
    let key = key_from_seed(require_key_seed());
    let old_frame = std::fs::read(require_env(ENV_OLD_FRAME)).expect("read old frame");
    let new_frame = std::fs::read(require_env(ENV_NEW_FRAME)).expect("read new frame");
    let expected_state = require_u64_env(ENV_EXPECT_STATE);
    let expected_nonce = require_u64_env(ENV_EXPECT_NONCE);
    let registry = ComponentRegistry::default();
    let mut client = AuthenticatedPredictionClient::with_persistent_watermark(key, &path)
        .expect("child reconnect prediction client");
    let loaded_nonce = client.last_nonce();
    assert_eq!(client.persistent_last(), loaded_nonce);

    let mut old_reader = old_frame.as_slice();
    let error = client
        .accept_frame(&mut old_reader, MAX_BYTES, &registry, 8)
        .expect_err("old cross-process frame must be rejected");
    assert!(
        error.to_string().to_lowercase().contains("replay"),
        "expected replay rejection, got {error}"
    );
    assert_eq!(client.confirmed_state(), None);
    assert_eq!(client.applied_input(), (0, 0));
    assert_eq!(client.last_nonce(), loaded_nonce);

    let mut new_reader = new_frame.as_slice();
    let installed = client
        .accept_frame(&mut new_reader, MAX_BYTES, &registry, 8)
        .expect("fresh cross-process frame must be accepted");
    assert!(installed.is_some(), "fresh frame installs a scene");
    assert_eq!(client.state_tick(), Some(expected_state));
    assert_eq!(client.last_nonce(), Some(expected_nonce));
    assert_eq!(client.persistent_last(), Some(expected_nonce));
    child_print(&[
        ("old_replay", "1".to_string()),
        ("loaded", format_option(loaded_nonce)),
        ("new_accepted", "1".to_string()),
        ("last", format_option(client.last_nonce())),
        ("persistent", format_option(client.persistent_last())),
        ("state", format_option(client.state_tick())),
    ]);
}

// ---------------------------------------------------------------------------
// Parent-side child process orchestration
// ---------------------------------------------------------------------------

struct ChildRequest {
    mode: &'static str,
    envs: Vec<(&'static str, String)>,
}

fn spawn_child(request: &ChildRequest) -> Child {
    let executable = std::env::current_exe().expect("resolve integration test executable");
    let mut command = Command::new(executable);
    command.args(["--exact", WORKER_TEST, "--nocapture"]);
    command.env(ENV_MODE, request.mode);
    for (name, value) in &request.envs {
        command.env(name, value);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command.spawn().expect("spawn child test process")
}

fn parse_child_records(stdout: &[u8]) -> Vec<BTreeMap<String, String>> {
    String::from_utf8_lossy(stdout)
        .lines()
        .filter_map(|line| line.strip_prefix(CHILD_PREFIX))
        .map(|fields| {
            fields
                .split_whitespace()
                .filter_map(|field| field.split_once('='))
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect()
        })
        .collect()
}

fn wait_child(child: Child) -> Vec<BTreeMap<String, String>> {
    let output = child
        .wait_with_output()
        .expect("wait for child test process");
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "child process failed with {}\nstdout:\n{stdout}\nstderr:\n{stderr}",
        output.status
    );
    let records = parse_child_records(&output.stdout);
    assert!(
        !records.is_empty(),
        "child produced no VOXY_CHILD records\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    records
}

fn run_child_request(request: &ChildRequest) -> Vec<BTreeMap<String, String>> {
    wait_child(spawn_child(request))
}

fn run_concurrent(requests: Vec<ChildRequest>) -> Vec<Vec<BTreeMap<String, String>>> {
    let children: Vec<Child> = requests.iter().map(spawn_child).collect();
    children.into_iter().map(wait_child).collect()
}

fn assert_no_lock_artifacts(dir: &Path) {
    let leftovers: Vec<String> = std::fs::read_dir(dir)
        .expect("read test directory")
        .map(|entry| {
            entry
                .expect("directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| {
            name.contains(".lock") || name.contains(".stale.") || name.contains(".reclaim")
        })
        .collect();
    assert!(
        leftovers.is_empty(),
        "multi-process lock artifacts left: {leftovers:?}"
    );
}

fn persistent_last(path: &Path, key: &ReplicationKey) -> Option<u64> {
    PersistentWatermark::load(path, key)
        .expect("load persistent watermark")
        .last()
}

// ---------------------------------------------------------------------------
// Multi-process qualification tests
// ---------------------------------------------------------------------------

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one process matrix verifies block disjointness, nonce uniqueness/monotonicity, persisted high-water and a parent follow-up reservation"
)]
fn server_nonce_blocks_are_disjoint_across_processes() {
    let started = Instant::now();
    let dir = TempDir::new("nonce");
    let nonce_path = dir.path().join("server.auth.nonce");
    let key = key_from_seed(0x72);
    const PROCESSES: usize = 4;
    const WALL_SEED: u64 = 1_000;
    const BLOCK_SIZE: u64 = 4;
    const COUNT: u64 = 6;

    let requests: Vec<ChildRequest> = (0..PROCESSES)
        .map(|_| ChildRequest {
            mode: "nonce",
            envs: vec![
                (ENV_NONCE_PATH, nonce_path.to_string_lossy().into_owned()),
                (ENV_KEY_SEED, "114".to_string()),
                (ENV_WALL_SEED, WALL_SEED.to_string()),
                (ENV_BLOCK_SIZE, BLOCK_SIZE.to_string()),
                (ENV_COUNT, COUNT.to_string()),
            ],
        })
        .collect();
    let runs = run_concurrent(requests);
    assert_eq!(runs.len(), PROCESSES);

    let mut all_blocks: Vec<ServerNonceBlock> = Vec::new();
    let mut all_nonces: Vec<u64> = Vec::new();
    for records in &runs {
        let mut blocks = Vec::new();
        let mut nonces = Vec::new();
        for record in records {
            if let Some(raw) = record.get("block") {
                let (base, end) = raw
                    .split_once(':')
                    .unwrap_or_else(|| panic!("invalid block field {raw:?}"));
                blocks.push(ServerNonceBlock {
                    base: base.parse().expect("block base"),
                    end: end.parse().expect("block end"),
                });
            }
            if let Some(raw) = record.get("nonce") {
                nonces.push(raw.parse::<u64>().expect("child nonce"));
            }
        }
        assert_eq!(
            nonces.len(),
            usize::try_from(COUNT).unwrap(),
            "child must generate requested nonce count"
        );
        assert!(
            nonces.windows(2).all(|pair| pair[0] < pair[1]),
            "nonces within one process must be strictly increasing: {nonces:?}"
        );
        assert!(
            nonces.iter().all(|nonce| blocks
                .iter()
                .any(|block| block.base <= *nonce && *nonce < block.end)),
            "every generated nonce must belong to a block reserved by that process: {blocks:?} vs {nonces:?}"
        );
        all_blocks.extend(blocks);
        all_nonces.extend(nonces);
    }

    // All generated nonces are unique across processes and blocks are disjoint,
    // contiguous and ordered from the shared seed.
    let mut sorted_nonces = all_nonces.clone();
    sorted_nonces.sort_unstable();
    sorted_nonces.dedup();
    assert_eq!(
        sorted_nonces.len(),
        all_nonces.len(),
        "nonces must be disjoint across processes: {all_nonces:?}"
    );
    all_blocks.sort_unstable_by_key(|block| block.base);
    let expected_blocks = PROCESSES * usize::try_from(COUNT.div_ceil(BLOCK_SIZE)).unwrap();
    assert_eq!(all_blocks.len(), expected_blocks, "{all_blocks:?}");
    assert_eq!(all_blocks[0].base, WALL_SEED, "{all_blocks:?}");
    for pair in all_blocks.windows(2) {
        assert!(
            pair[0].end <= pair[1].base,
            "reserved blocks must not overlap: {all_blocks:?}"
        );
        assert_eq!(
            pair[0].end, pair[1].base,
            "reserved blocks must be contiguous: {all_blocks:?}"
        );
    }
    let expected_end = WALL_SEED + u64::try_from(expected_blocks).unwrap() * BLOCK_SIZE;
    assert_eq!(
        all_blocks.last().unwrap().end,
        expected_end,
        "{all_blocks:?}"
    );

    let persisted = ServerNonceCounter::read_reserved_block(&nonce_path, &key)
        .expect("read persisted nonce block")
        .expect("persisted block exists");
    assert_eq!(persisted, *all_blocks.last().unwrap());
    assert_eq!(
        persisted,
        ServerNonceBlock {
            base: expected_end - BLOCK_SIZE,
            end: expected_end,
        }
    );

    // A parent-side fresh instance reserves the next disjoint block above every
    // child-generated nonce and persists the advanced high-water.
    let mut follow_up =
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, WALL_SEED, BLOCK_SIZE)
            .expect("parent follow-up reservation");
    assert_eq!(
        follow_up.reserved_block(),
        ServerNonceBlock {
            base: expected_end,
            end: expected_end + BLOCK_SIZE,
        }
    );
    let next_nonce = follow_up.next_nonce().expect("parent follow-up nonce");
    assert_eq!(next_nonce, expected_end);
    assert!(next_nonce > *all_nonces.iter().max().unwrap());
    assert_eq!(
        ServerNonceCounter::read_reserved_block(&nonce_path, &key).unwrap(),
        Some(follow_up.reserved_block())
    );
    assert_no_lock_artifacts(dir.path());
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(20),
        "multi-process nonce test exceeded bound: {elapsed:?}"
    );
    eprintln!(
        "multiprocess nonce: processes={PROCESSES} nonces={} blocks={expected_blocks} follow_up_base={next_nonce} elapsed={elapsed:?}",
        all_nonces.len()
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one process matrix verifies concurrent watermark high-water convergence, cross-process replay rejection and non-regressing persisted high-water across phases"
)]
fn persistent_watermark_high_water_and_replay_across_processes() {
    let started = Instant::now();
    let dir = TempDir::new("watermark");
    let path = dir.path().join("client.auth.watermark");
    let key = key_from_seed(0x73);
    let initial = 100_u64;
    PersistentWatermark::load(&path, &key)
        .expect("initial watermark")
        .accept(initial)
        .expect("persist initial watermark");

    let targets = [104_u64, 101, 103, 102];
    let peak = *targets.iter().max().unwrap();
    let requests: Vec<ChildRequest> = targets
        .iter()
        .map(|target| ChildRequest {
            mode: "watermark",
            envs: vec![
                (ENV_WATERMARK_PATH, path.to_string_lossy().into_owned()),
                (ENV_KEY_SEED, "115".to_string()),
                (ENV_TARGET, target.to_string()),
            ],
        })
        .collect();
    let runs = run_concurrent(requests);
    let mut accepted_targets = Vec::new();
    for (index, records) in runs.iter().enumerate() {
        let record = &records[0];
        let target = parse_u64(record, "target");
        assert_eq!(target, targets[index]);
        let accepted = parse_u64(record, "accepted");
        let replay = parse_u64(record, "replay");
        let last = parse_option(record.get("last").expect("last field"));
        if accepted == 1 {
            assert_eq!(replay, 0);
            assert_eq!(last, Some(target), "accepted child must advance high-water");
            assert!(target > initial);
            accepted_targets.push(target);
        } else {
            assert_eq!(replay, 1);
            let stored = parse_option(record.get("stored").expect("stored field"))
                .expect("replay reports the stored high-water");
            assert!(
                stored >= target && stored <= peak,
                "replay must observe a high-water covering its target: target={target}, stored={stored:?}"
            );
            assert!(
                last.is_some_and(|last| last >= initial && last <= peak),
                "child-in-memory watermark must stay within observed bounds: {last:?}"
            );
        }
    }
    assert!(
        accepted_targets.contains(&peak),
        "highest target {peak} must be accepted across the concurrent batch: {accepted_targets:?}"
    );
    assert_eq!(persistent_last(&path, &key), Some(peak));
    assert_eq!(
        PersistentWatermark::load(&path, &key).unwrap().last(),
        Some(peak),
        "persisted high-water must equal the highest accepted target"
    );

    // Cross-process replay of a lower nonce does not regress the high-water.
    let old_replay = run_child_request(&ChildRequest {
        mode: "watermark",
        envs: vec![
            (ENV_WATERMARK_PATH, path.to_string_lossy().into_owned()),
            (ENV_KEY_SEED, "115".to_string()),
            (ENV_TARGET, "50".to_string()),
        ],
    });
    let record = &old_replay[0];
    assert_eq!(parse_u64(record, "accepted"), 0);
    assert_eq!(parse_u64(record, "replay"), 1);
    assert_eq!(parse_u64(record, "target"), 50);
    assert_eq!(
        parse_option(record.get("last").expect("last field")),
        Some(peak)
    );
    assert_eq!(persistent_last(&path, &key), Some(peak));

    // A higher nonce advances the high-water from another process.
    let advance = peak + 1;
    let advanced = run_child_request(&ChildRequest {
        mode: "watermark",
        envs: vec![
            (ENV_WATERMARK_PATH, path.to_string_lossy().into_owned()),
            (ENV_KEY_SEED, "115".to_string()),
            (ENV_TARGET, advance.to_string()),
        ],
    });
    let record = &advanced[0];
    assert_eq!(parse_u64(record, "accepted"), 1);
    assert_eq!(parse_u64(record, "replay"), 0);
    assert_eq!(parse_u64(record, "target"), advance);
    assert_eq!(
        parse_option(record.get("last").expect("last field")),
        Some(advance)
    );
    assert_eq!(persistent_last(&path, &key), Some(advance));

    // Replaying the previous accepted high-water is now stale and leaves the
    // persisted maximum unchanged.
    let replay_peak = run_child_request(&ChildRequest {
        mode: "watermark",
        envs: vec![
            (ENV_WATERMARK_PATH, path.to_string_lossy().into_owned()),
            (ENV_KEY_SEED, "115".to_string()),
            (ENV_TARGET, peak.to_string()),
        ],
    });
    let record = &replay_peak[0];
    assert_eq!(parse_u64(record, "accepted"), 0);
    assert_eq!(parse_u64(record, "replay"), 1);
    assert_eq!(
        parse_option(record.get("stored").expect("stored field")),
        Some(advance)
    );
    assert_eq!(persistent_last(&path, &key), Some(advance));
    assert_no_lock_artifacts(dir.path());
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(20),
        "multi-process watermark test exceeded bound: {elapsed:?}"
    );
    eprintln!(
        "multiprocess watermark: accepted_batch={accepted_targets:?} peak={peak} advance={advance} elapsed={elapsed:?}"
    );
}

fn basic_snapshot(tick: u64) -> TickSnapshot {
    TickSnapshot::from_document(
        tick,
        SceneDocument {
            version: 1,
            objects: Vec::new(),
        },
    )
    .expect("valid empty scene snapshot")
}

fn prediction_frame(
    key: &ReplicationKey,
    nonce: u64,
    applied_sequence: u64,
    applied_tick: u64,
    state_tick: u64,
) -> Vec<u8> {
    let prediction = PredictionUpdate {
        applied_sequence,
        applied_tick,
        state_tick,
        update: SnapshotUpdate::Full(Cow::Owned(basic_snapshot(state_tick))),
    };
    let mut bytes = Vec::new();
    prediction
        .write_authenticated_frame(&mut bytes, nonce, key, MAX_BYTES)
        .expect("write signed prediction frame");
    bytes
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one process matrix verifies initial durable prediction acceptance, cross-process replay rejection, two reconnects and parent continuation above the shared persistent watermark"
)]
fn authenticated_prediction_client_replay_and_reconnect_across_processes() {
    let started = Instant::now();
    let dir = TempDir::new("prediction");
    let watermark_path = dir.path().join("client.auth.watermark");
    let key = key_from_seed(0x74);
    let old_frame = prediction_frame(&key, 100, 1, 2, 3);
    let frame1 = prediction_frame(&key, 101, 2, 4, 4);
    let frame2 = prediction_frame(&key, 102, 3, 5, 5);
    let frame3 = prediction_frame(&key, 103, 4, 6, 6);
    let old_path = dir.path().join("old.frame");
    let frame1_path = dir.path().join("frame1.frame");
    let frame2_path = dir.path().join("frame2.frame");
    std::fs::write(&old_path, &old_frame).expect("write old frame");
    std::fs::write(&frame1_path, &frame1).expect("write frame1");
    std::fs::write(&frame2_path, &frame2).expect("write frame2");

    // Process A accepts the initial signed frame and persists nonce 100.
    let initial = run_child_request(&ChildRequest {
        mode: "prediction_initial",
        envs: vec![
            (
                ENV_WATERMARK_PATH,
                watermark_path.to_string_lossy().into_owned(),
            ),
            (ENV_KEY_SEED, "116".to_string()),
            (ENV_OLD_FRAME, old_path.to_string_lossy().into_owned()),
        ],
    });
    let record = &initial[0];
    assert_eq!(parse_u64(record, "accepted"), 1);
    assert_eq!(parse_option(record.get("last").expect("last")), Some(100));
    assert_eq!(
        parse_option(record.get("persistent").expect("persistent")),
        Some(100)
    );
    assert_eq!(parse_option(record.get("state").expect("state")), Some(3));
    assert_eq!(persistent_last(&watermark_path, &key), Some(100));

    // Process B reconnects, rejects Process A's frame as replay, and accepts a
    // fresh signed frame above the persisted high-water.
    let reconnect_b = run_child_request(&ChildRequest {
        mode: "prediction_replay",
        envs: vec![
            (
                ENV_WATERMARK_PATH,
                watermark_path.to_string_lossy().into_owned(),
            ),
            (ENV_KEY_SEED, "116".to_string()),
            (ENV_OLD_FRAME, old_path.to_string_lossy().into_owned()),
            (ENV_NEW_FRAME, frame1_path.to_string_lossy().into_owned()),
            (ENV_EXPECT_STATE, "4".to_string()),
            (ENV_EXPECT_NONCE, "101".to_string()),
        ],
    });
    let record = &reconnect_b[0];
    assert_eq!(parse_u64(record, "old_replay"), 1);
    assert_eq!(
        parse_option(record.get("loaded").expect("loaded")),
        Some(100)
    );
    assert_eq!(parse_u64(record, "new_accepted"), 1);
    assert_eq!(parse_option(record.get("last").expect("last")), Some(101));
    assert_eq!(
        parse_option(record.get("persistent").expect("persistent")),
        Some(101)
    );
    assert_eq!(parse_option(record.get("state").expect("state")), Some(4));
    assert_eq!(persistent_last(&watermark_path, &key), Some(101));

    // Process C reconnects again: the original frame is still rejected and a
    // second fresh frame advances the high-water to 102.
    let reconnect_c = run_child_request(&ChildRequest {
        mode: "prediction_replay",
        envs: vec![
            (
                ENV_WATERMARK_PATH,
                watermark_path.to_string_lossy().into_owned(),
            ),
            (ENV_KEY_SEED, "116".to_string()),
            (ENV_OLD_FRAME, old_path.to_string_lossy().into_owned()),
            (ENV_NEW_FRAME, frame2_path.to_string_lossy().into_owned()),
            (ENV_EXPECT_STATE, "5".to_string()),
            (ENV_EXPECT_NONCE, "102".to_string()),
        ],
    });
    let record = &reconnect_c[0];
    assert_eq!(parse_u64(record, "old_replay"), 1);
    assert_eq!(
        parse_option(record.get("loaded").expect("loaded")),
        Some(101)
    );
    assert_eq!(parse_u64(record, "new_accepted"), 1);
    assert_eq!(parse_option(record.get("last").expect("last")), Some(102));
    assert_eq!(
        parse_option(record.get("persistent").expect("persistent")),
        Some(102)
    );
    assert_eq!(parse_option(record.get("state").expect("state")), Some(5));
    assert_eq!(persistent_last(&watermark_path, &key), Some(102));

    // Parent reconnects with the same durable watermark: cross-process replay
    // is rejected before state changes, then a higher frame continues cleanly.
    let registry = ComponentRegistry::default();
    let mut parent_client =
        AuthenticatedPredictionClient::with_persistent_watermark(key.clone(), &watermark_path)
            .expect("parent reconnect prediction client");
    assert_eq!(parent_client.last_nonce(), Some(102));
    assert_eq!(parent_client.persistent_last(), Some(102));
    let mut replay_reader = old_frame.as_slice();
    let error = parent_client
        .accept_frame(&mut replay_reader, MAX_BYTES, &registry, 8)
        .expect_err("parent replay of cross-process frame must fail");
    assert!(
        error.to_string().to_lowercase().contains("replay"),
        "{error}"
    );
    assert_eq!(parent_client.confirmed_state(), None);
    assert_eq!(parent_client.applied_input(), (0, 0));
    assert_eq!(parent_client.last_nonce(), Some(102));

    let mut fresh_reader = frame3.as_slice();
    parent_client
        .accept_frame(&mut fresh_reader, MAX_BYTES, &registry, 8)
        .expect("parent fresh prediction frame accepted")
        .expect("parent fresh frame installs scene");
    let expected6 = basic_snapshot(6);
    assert_eq!(
        parent_client.confirmed_state(),
        Some((expected6.tick, expected6.state_crc32c))
    );
    assert_eq!(parent_client.applied_input(), (4, 6));
    assert_eq!(parent_client.last_nonce(), Some(103));
    assert_eq!(persistent_last(&watermark_path, &key), Some(103));
    assert_no_lock_artifacts(dir.path());
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(20),
        "multi-process prediction test exceeded bound: {elapsed:?}"
    );
    eprintln!(
        "multiprocess prediction: initial=100 reconnect=101,102 parent=103 elapsed={elapsed:?}"
    );
}
