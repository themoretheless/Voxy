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
//! | [`anchored_epoch_updates_converge_across_processes`] | 4 concurrent children + parent | epoch lock serialization, maximum convergence, anchor companion, stale lower-epoch rejection |
//! | [`anchored_watermark_and_nonce_state_reject_rollback_deletion_and_torn_pairs`] | parent | primary-only rollback, companion/primary deletion, torn pair, whole-pair reset limit |
//! | [`full_pair_rollback_replays_older_watermark_and_nonce_blocks`] | parent | documented full-pair rollback inherent limit: replay of older nonce/block |
//! | [`unlocked_watermark_and_nonce_readers_retry_torn_pairs_and_fail_closed`] | writer + reader threads | bounded transient torn-pair retries, monotonic reads, persistent mismatch fail-closed |
//! | [`identity_authorization_and_revocation_across_processes`] | 4 concurrent children + sequential children + parent | per-identity nonce blocks across processes, capability denial, revocation and downgrade hot reload |

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use voxy_scene::{
    AuthenticatedPredictionClient, ComponentRegistry, IdentityAuthority, IdentityCommand,
    IdentityRequest, PersistentClientEpoch, PersistentWatermark, PredictionUpdate, ReplicationKey,
    SceneDocument, ServerNonceBlock, ServerNonceCounter, SnapshotBaseline, SnapshotUpdate,
    TickSnapshot, WatermarkFileError, encode_baseline_body, encode_identity_request,
    state_anchor_path,
};

const MAX_BYTES: usize = 256 * 1024;
const CHILD_PREFIX: &str = "VOXY_CHILD:";
const WORKER_TEST: &str = "auth_multiprocess_child_worker";
const ENV_MODE: &str = "VOXY_AUTH_CHILD_MODE";
const ENV_KEY_SEED: &str = "VOXY_AUTH_CHILD_KEY_SEED";
const ENV_NONCE_PATH: &str = "VOXY_AUTH_CHILD_NONCE_PATH";
const ENV_EPOCH_PATH: &str = "VOXY_AUTH_CHILD_EPOCH_PATH";
const ENV_IDENTITY_CONFIG: &str = "VOXY_AUTH_CHILD_IDENTITY_CONFIG";
const ENV_IDENTITY_NAME: &str = "VOXY_AUTH_CHILD_IDENTITY_NAME";
const ENV_IDENTITY_COMMAND: &str = "VOXY_AUTH_CHILD_IDENTITY_COMMAND";
const ENV_IDENTITY_SESSION: &str = "VOXY_AUTH_CHILD_IDENTITY_SESSION";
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

fn child_epoch() {
    let path = PathBuf::from(require_env(ENV_EPOCH_PATH));
    let key = key_from_seed(require_key_seed());
    let target = require_u64_env(ENV_TARGET);
    let mut epoch = PersistentClientEpoch::load(&path, Some(&key)).expect("child load epoch");
    let accepted = epoch.accept(target).is_ok();
    child_print(&[
        ("target", target.to_string()),
        ("epoch", epoch.epoch().to_string()),
        ("accepted", accepted.to_string()),
    ]);
}

fn child_identity() {
    let config = PathBuf::from(require_env(ENV_IDENTITY_CONFIG));
    let identity = require_env(ENV_IDENTITY_NAME);
    let command = match require_env(ENV_IDENTITY_COMMAND).as_str() {
        "watch" => IdentityCommand::Snapshot,
        "save" => IdentityCommand::Save,
        "send" => IdentityCommand::SequencedInput,
        "applied" => IdentityCommand::Applied,
        other => panic!("unknown child identity command {other}"),
    };
    let session = require_u64_env(ENV_IDENTITY_SESSION);
    let key = key_from_seed(require_key_seed());
    let authority = IdentityAuthority::new(&config, 1).expect("child identity authority");
    let body = match command {
        IdentityCommand::Snapshot => encode_baseline_body(SnapshotBaseline::Full).unwrap(),
        IdentityCommand::SequencedInput => vec![0, 0, 0, 0, 0, 0, 0, 1, 0],
        _ => Vec::new(),
    };
    let request = encode_identity_request(&key, command, &identity, session, 1, &body)
        .and_then(|bytes| IdentityRequest::read_frame(&mut bytes.as_slice(), 1024 * 1024))
        .expect("child identity request");
    let mut fields = vec![("identity", identity), ("session", session.to_string())];
    match authority.authorize(command, &request, None) {
        Ok(authorized) => {
            fields.push(("allowed", "1".to_string()));
            fields.push(("role", authorized.role().to_string()));
            fields.push(("nonce", authorized.nonce().to_string()));
            fields.push(("epoch", authorized.epoch().to_string()));
        }
        Err(error) => {
            fields.push(("allowed", "0".to_string()));
            fields.push(("reason", error.reason().to_string()));
            fields.push(("error", error.to_string()));
        }
    }
    child_print(&fields);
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
        "epoch" => child_epoch(),
        "identity" => child_identity(),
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

#[test]
fn anchored_epoch_updates_converge_across_processes() {
    let started = Instant::now();
    let dir = TempDir::new("epoch");
    let path = dir.path().join("auth.epoch");
    let key = key_from_seed(0x77);
    let mut initial = PersistentClientEpoch::load(&path, Some(&key)).expect("initial epoch");
    initial.accept(100).expect("initial epoch write");
    drop(initial);

    let targets = [200_u64, 201, 202, 203];
    let requests: Vec<ChildRequest> = targets
        .iter()
        .map(|target| ChildRequest {
            mode: "epoch",
            envs: vec![
                (ENV_EPOCH_PATH, path.to_string_lossy().into_owned()),
                (ENV_KEY_SEED, "119".to_string()),
                (ENV_TARGET, target.to_string()),
            ],
        })
        .collect();
    let results = run_concurrent(requests);
    for (target, records) in targets.iter().zip(results) {
        let record = &records[0];
        assert_eq!(parse_u64(record, "target"), *target);
        assert!(record.contains_key("accepted"), "missing accepted field");
    }
    let final_epoch = PersistentClientEpoch::load(&path, Some(&key))
        .expect("load converged epoch")
        .epoch();
    assert_eq!(
        final_epoch, 203,
        "concurrent epoch updates must converge to the maximum"
    );
    assert!(
        state_anchor_path(&path).exists(),
        "epoch companion anchor must accompany primary state"
    );
    assert_no_lock_artifacts(dir.path());

    // Parent continuation above the converged maximum succeeds; a stale lower
    // epoch is rejected without changing the anchored pair.
    let before = std::fs::read(&path).expect("read epoch before stale");
    let mut next = PersistentClientEpoch::load(&path, Some(&key)).expect("load next epoch");
    assert!(
        next.accept(203).is_ok(),
        "equal epoch is an idempotent no-op"
    );
    assert!(next.accept(202).is_err(), "stale lower epoch must fail");
    assert_eq!(
        std::fs::read(&path).expect("read epoch after stale"),
        before
    );
    next.accept(204).expect("higher epoch accepted");
    assert_eq!(
        PersistentClientEpoch::load(&path, Some(&key))
            .expect("reload epoch")
            .epoch(),
        204
    );
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "multi-process epoch test exceeded bound: {:?}",
        started.elapsed()
    );
}

#[test]
fn anchored_watermark_and_nonce_state_reject_rollback_deletion_and_torn_pairs() {
    let dir = TempDir::new("anchors");
    let key = key_from_seed(0x7a);

    // Watermark anchor: rollback, torn pair, companion deletion and primary
    // deletion all fail closed; deleting the whole trusted pair is the
    // documented inherent reset limit.
    let watermark_path = dir.path().join("auth.watermark");
    let watermark_anchor = state_anchor_path(&watermark_path);
    let mut watermark = PersistentWatermark::load(&watermark_path, &key).expect("load watermark");
    watermark.accept(10).expect("accept 10");
    let primary10 = std::fs::read(&watermark_path).expect("read primary 10");
    let anchor10 = std::fs::read(&watermark_anchor).expect("read anchor 10");
    watermark.accept(20).expect("accept 20");
    let primary20 = std::fs::read(&watermark_path).expect("read primary 20");
    let anchor20 = std::fs::read(&watermark_anchor).expect("read anchor 20");

    std::fs::write(&watermark_path, &primary10).expect("rollback primary");
    assert!(
        PersistentWatermark::load(&watermark_path, &key).is_err(),
        "rolled-back watermark primary must fail closed"
    );
    std::fs::write(&watermark_path, &primary20).expect("restore primary");
    assert!(
        PersistentWatermark::load(&watermark_path, &key).is_ok(),
        "current anchored pair loads"
    );
    std::fs::write(&watermark_anchor, &anchor10).expect("old anchor");
    assert!(
        PersistentWatermark::load(&watermark_path, &key).is_err(),
        "torn watermark pair must fail closed"
    );
    std::fs::write(&watermark_anchor, &anchor20).expect("restore anchor");
    std::fs::remove_file(&watermark_anchor).expect("delete anchor");
    assert!(
        PersistentWatermark::load(&watermark_path, &key).is_err(),
        "deleted watermark companion must fail closed"
    );
    std::fs::write(&watermark_anchor, &anchor20).expect("restore anchor");
    std::fs::remove_file(&watermark_path).expect("delete primary");
    assert!(
        PersistentWatermark::load(&watermark_path, &key).is_err(),
        "deleted watermark primary must fail closed"
    );
    std::fs::remove_file(&watermark_anchor).expect("delete anchor");
    assert_eq!(
        PersistentWatermark::load(&watermark_path, &key)
            .expect("whole trusted pair removed")
            .last(),
        None,
        "removing the whole trusted watermark state is the inherent reset limit"
    );

    // Server nonce anchor: same rollback/deletion/torn checks around the
    // durable reserved-block high-water.
    let nonce_path = dir.path().join("auth.nonce");
    let nonce_anchor = state_anchor_path(&nonce_path);
    let counter =
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, 10, 5).expect("initial block");
    assert_eq!(counter.reserved_block().base, 10);
    let nonce_primary10 = std::fs::read(&nonce_path).expect("read nonce primary 10");
    let nonce_anchor10 = std::fs::read(&nonce_anchor).expect("read nonce anchor 10");
    drop(counter);
    let counter =
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, 100, 5).expect("second block");
    assert_eq!(counter.reserved_block().base, 100);
    drop(counter);
    let nonce_primary100 = std::fs::read(&nonce_path).expect("read nonce primary 100");
    let nonce_anchor100 = std::fs::read(&nonce_anchor).expect("read nonce anchor 100");
    assert!(
        ServerNonceCounter::read_reserved_block(&nonce_path, &key)
            .expect("current nonce block")
            .is_some()
    );

    std::fs::write(&nonce_path, &nonce_primary10).expect("rollback nonce primary");
    assert!(
        ServerNonceCounter::read_reserved_block(&nonce_path, &key).is_err(),
        "rolled-back nonce primary must fail closed"
    );
    std::fs::write(&nonce_path, &nonce_primary100).expect("restore nonce primary");
    std::fs::write(&nonce_anchor, &nonce_anchor10).expect("old nonce anchor");
    assert!(
        ServerNonceCounter::read_reserved_block(&nonce_path, &key).is_err(),
        "torn nonce pair must fail closed"
    );
    std::fs::write(&nonce_anchor, &nonce_anchor100).expect("restore nonce anchor");
    std::fs::remove_file(&nonce_path).expect("delete nonce primary");
    assert!(
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, 0, 5).is_err(),
        "deleted nonce primary must fail closed"
    );
    std::fs::write(&nonce_path, &nonce_primary100).expect("restore nonce primary");
    std::fs::remove_file(&nonce_anchor).expect("delete nonce anchor");
    assert!(
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, 0, 5).is_err(),
        "deleted nonce companion must fail closed"
    );
    std::fs::remove_file(&nonce_path).expect("delete nonce primary");
    assert_eq!(
        ServerNonceCounter::read_reserved_block(&nonce_path, &key)
            .expect("whole trusted nonce pair removed"),
        None,
        "removing the whole trusted nonce state is the inherent reset limit"
    );
}

#[test]
fn full_pair_rollback_replays_older_watermark_and_nonce_blocks() {
    let dir = TempDir::new("full-pair-rollback");
    let key = key_from_seed(0x7b);

    // Watermark: restoring BOTH current files to an older internally consistent
    // authentic pair is not detectable without an external monotonic anchor.
    // Primary-only rollback (one line above) fails closed, but full-pair rollback
    // lets a nonce below the pre-rollback high-water (20) be accepted (15).
    let watermark_path = dir.path().join("auth.watermark");
    let watermark_anchor = state_anchor_path(&watermark_path);
    let mut watermark = PersistentWatermark::load(&watermark_path, &key).expect("load watermark");
    watermark.accept(10).expect("accept 10");
    let primary10 = std::fs::read(&watermark_path).expect("read primary 10");
    let anchor10 = std::fs::read(&watermark_anchor).expect("read anchor 10");
    watermark.accept(20).expect("accept 20");
    drop(watermark);
    std::fs::write(&watermark_path, &primary10).expect("restore primary pair");
    std::fs::write(&watermark_anchor, &anchor10).expect("restore anchor pair");
    let mut rolled_back_watermark =
        PersistentWatermark::load(&watermark_path, &key).expect("full pair is consistent");
    assert_eq!(
        rolled_back_watermark.last(),
        Some(10),
        "full-pair rollback restores the older time point"
    );
    rolled_back_watermark
        .accept(15)
        .expect("replayed nonce below pre-rollback high-water is accepted");
    assert_eq!(rolled_back_watermark.last(), Some(15));

    // Server nonce: same inherent limit lets an older reserved block be
    // restored and previously issued nonce values be reserved again.
    let nonce_path = dir.path().join("auth.nonce");
    let nonce_anchor = state_anchor_path(&nonce_path);
    let counter =
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, 10, 5).expect("initial block");
    assert_eq!(counter.reserved_block().base, 10);
    let nonce_primary10 = std::fs::read(&nonce_path).expect("read nonce primary 10");
    let nonce_anchor10 = std::fs::read(&nonce_anchor).expect("read nonce anchor 10");
    drop(counter);
    let counter =
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, 100, 5).expect("second block");
    assert_eq!(counter.reserved_block().base, 100);
    drop(counter);
    std::fs::write(&nonce_path, &nonce_primary10).expect("restore nonce primary pair");
    std::fs::write(&nonce_anchor, &nonce_anchor10).expect("restore nonce anchor pair");
    assert_eq!(
        ServerNonceCounter::read_reserved_block(&nonce_path, &key)
            .expect("full nonce pair is consistent"),
        Some(ServerNonceBlock { base: 10, end: 15 })
    );
    let reissued = ServerNonceCounter::load_or_reserve(&nonce_path, &key, 0, 5)
        .expect("reserve after rollback");
    assert_eq!(
        reissued.reserved_block(),
        ServerNonceBlock { base: 15, end: 20 },
        "full-pair rollback permits reissuing nonces from 15..20"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one concurrency regression covers unlocked readers for watermark and nonce plus persistent mismatch fail-closed"
)]
fn unlocked_watermark_and_nonce_readers_retry_torn_pairs_and_fail_closed() {
    let dir = TempDir::new("reader-writer");
    let key = key_from_seed(0x7c);

    // Watermark: a writer performs many companion+primary update pairs while
    // an unlocked reader repeatedly loads; transient torn pairs are retried,
    // never surfaced as spurious failures, and observed values stay monotonic.
    let watermark_path = dir.path().join("auth.watermark");
    let watermark_anchor = state_anchor_path(&watermark_path);
    {
        let mut watermark = PersistentWatermark::load(&watermark_path, &key).unwrap();
        watermark.accept(100).unwrap();
    }
    let watermark_primary100 = std::fs::read(&watermark_path).unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let writer_path = watermark_path.clone();
    let writer_key = key.clone();
    let writer_barrier = std::sync::Arc::clone(&barrier);
    let writer_done = std::sync::Arc::clone(&done);
    let writer = std::thread::spawn(move || {
        let mut watermark = PersistentWatermark::load(&writer_path, &writer_key).unwrap();
        writer_barrier.wait();
        for step in 1..=30_u64 {
            watermark.accept(100 + step).unwrap();
        }
        writer_done.store(true, Ordering::Release);
    });
    let reader_barrier = std::sync::Arc::clone(&barrier);
    let reader_done = std::sync::Arc::clone(&done);
    let reader_path = watermark_path.clone();
    let reader_key = key.clone();
    let reader = std::thread::spawn(move || {
        reader_barrier.wait();
        let mut last = 100_u64;
        let mut reads = 0_usize;
        while !reader_done.load(Ordering::Acquire) || reads < 25 {
            let loaded = PersistentWatermark::load(&reader_path, &reader_key)
                .expect("unlocked watermark reader must retry transient torn pairs");
            let value = loaded.last().expect("watermark present after first write");
            assert!(
                value >= last && value <= 130,
                "non-monotonic watermark {value} after {last}"
            );
            last = value;
            reads += 1;
        }
        (last, reads)
    });
    writer.join().unwrap();
    let (last_watermark, reads) = reader.join().unwrap();
    assert!(reads >= 25);
    assert!(last_watermark <= 130);
    assert_eq!(
        PersistentWatermark::load(&watermark_path, &key)
            .unwrap()
            .last(),
        Some(130)
    );

    // A genuine persistent mismatch still fails closed after bounded retries.
    let watermark_final = std::fs::read(&watermark_path).unwrap();
    std::fs::write(&watermark_path, &watermark_primary100).unwrap();
    let started = Instant::now();
    let error = PersistentWatermark::load(&watermark_path, &key).unwrap_err();
    assert!(
        error.to_string().contains("anchor") || error.to_string().contains("watermark"),
        "unexpected watermark mismatch error: {error}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "watermark retry bound exceeded: {:?}",
        started.elapsed()
    );
    assert!(watermark_anchor.exists());
    std::fs::write(&watermark_path, &watermark_final).unwrap();
    assert_eq!(
        PersistentWatermark::load(&watermark_path, &key)
            .unwrap()
            .last(),
        Some(130)
    );

    // Server nonce: same concurrent reader/writer check for reserved blocks.
    let nonce_path = dir.path().join("auth.nonce");
    let nonce_anchor = state_anchor_path(&nonce_path);
    let initial_block = ServerNonceCounter::load_or_reserve(&nonce_path, &key, 10, 1)
        .unwrap()
        .reserved_block();
    assert_eq!(initial_block.base, 10);
    let nonce_primary10 = std::fs::read(&nonce_path).unwrap();
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let writer_path = nonce_path.clone();
    let writer_key = key.clone();
    let writer_barrier = std::sync::Arc::clone(&barrier);
    let writer_done = std::sync::Arc::clone(&done);
    let writer = std::thread::spawn(move || {
        let mut counter =
            ServerNonceCounter::load_or_reserve(&writer_path, &writer_key, 10, 1).unwrap();
        writer_barrier.wait();
        for _ in 0..20 {
            counter.next_nonce().unwrap();
        }
        writer_done.store(true, Ordering::Release);
    });
    let reader_barrier = std::sync::Arc::clone(&barrier);
    let reader_done = std::sync::Arc::clone(&done);
    let reader_path = nonce_path.clone();
    let reader_key = key.clone();
    let reader = std::thread::spawn(move || {
        reader_barrier.wait();
        let mut last_base = initial_block.base;
        let mut reads = 0_usize;
        while !reader_done.load(Ordering::Acquire) || reads < 20 {
            let block = ServerNonceCounter::read_reserved_block(&reader_path, &reader_key)
                .expect("unlocked nonce reader must retry transient torn pairs")
                .expect("nonce block present after initial reserve");
            assert!(
                block.base >= last_base && block.base < initial_block.base + 64,
                "non-monotonic nonce block {}:{} after {last_base}",
                block.base,
                block.end
            );
            last_base = block.base;
            reads += 1;
        }
        (last_base, reads)
    });
    writer.join().unwrap();
    let (last_base, reads) = reader.join().unwrap();
    assert!(reads >= 20);
    let final_block = ServerNonceCounter::read_reserved_block(&nonce_path, &key)
        .unwrap()
        .expect("final nonce block");
    assert!(final_block.base > initial_block.base);
    assert!(last_base <= final_block.base);

    let nonce_final = std::fs::read(&nonce_path).unwrap();
    std::fs::write(&nonce_path, &nonce_primary10).unwrap();
    let started = Instant::now();
    let error = ServerNonceCounter::read_reserved_block(&nonce_path, &key).unwrap_err();
    assert!(
        error.to_string().contains("anchor") || error.to_string().contains("nonce"),
        "unexpected nonce mismatch error: {error}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "nonce retry bound exceeded: {:?}",
        started.elapsed()
    );
    assert!(nonce_anchor.exists());
    std::fs::write(&nonce_path, &nonce_final).unwrap();
    assert_eq!(
        ServerNonceCounter::read_reserved_block(&nonce_path, &key)
            .unwrap()
            .map(|block| block.base),
        Some(final_block.base)
    );
}

fn write_identity_artifact(path: &Path, seed: u8) {
    std::fs::write(path, format!("{seed:02x}").repeat(32)).expect("write identity key");
}

fn write_identity_config(path: &Path, alice_role: &str, bob_revoked: bool) {
    let roles = serde_json::json!({
        "controller": ["watch", "save", "send", "applied", "checkpoint", "character", "prediction", "input"],
        "spectator": ["watch", "applied"],
        "observer": ["watch"],
    });
    let revoked = if bob_revoked {
        serde_json::json!(["bob"])
    } else {
        serde_json::json!([])
    };
    let config = serde_json::json!({
        "version": 1,
        "roles": roles,
        "revoked": revoked,
        "identities": [
            {"name": "alice", "role": alice_role, "key_file": "alice.key"},
            {"name": "bob", "role": "spectator", "key_file": "bob.key"},
        ],
    });
    let temporary = path.with_extension("tmp");
    std::fs::write(
        &temporary,
        serde_json::to_vec_pretty(&config).expect("config JSON"),
    )
    .expect("write identity config temp");
    std::fs::rename(&temporary, path).expect("rename identity config");
}

fn identity_child_request(
    config: &Path,
    identity: &str,
    seed: u8,
    command: &str,
    session: u64,
) -> Vec<BTreeMap<String, String>> {
    run_child_request(&ChildRequest {
        mode: "identity",
        envs: vec![
            (ENV_IDENTITY_CONFIG, config.to_string_lossy().into_owned()),
            (ENV_IDENTITY_NAME, identity.to_string()),
            (ENV_KEY_SEED, seed.to_string()),
            (ENV_IDENTITY_COMMAND, command.to_string()),
            (ENV_IDENTITY_SESSION, session.to_string()),
        ],
    })
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one multi-process identity matrix covers concurrent nonce blocks, capability denial, revocation and downgrade reload"
)]
fn identity_authorization_and_revocation_across_processes() {
    let dir = TempDir::new("identity");
    let config = dir.path().join("identities.json");
    let alice_key_path = dir.path().join("alice.key");
    let bob_key_path = dir.path().join("bob.key");
    write_identity_artifact(&alice_key_path, 0xa1);
    write_identity_artifact(&bob_key_path, 0xb2);
    write_identity_config(&config, "controller", false);

    // Concurrent processes authorize through separate authorities sharing the
    // per-identity nonce files; capability denial never consumes a reply nonce.
    let requests = vec![
        ChildRequest {
            mode: "identity",
            envs: vec![
                (ENV_IDENTITY_CONFIG, config.to_string_lossy().into_owned()),
                (ENV_IDENTITY_NAME, "alice".into()),
                (ENV_KEY_SEED, "161".into()),
                (ENV_IDENTITY_COMMAND, "watch".into()),
                (ENV_IDENTITY_SESSION, "1001".into()),
            ],
        },
        ChildRequest {
            mode: "identity",
            envs: vec![
                (ENV_IDENTITY_CONFIG, config.to_string_lossy().into_owned()),
                (ENV_IDENTITY_NAME, "alice".into()),
                (ENV_KEY_SEED, "161".into()),
                (ENV_IDENTITY_COMMAND, "watch".into()),
                (ENV_IDENTITY_SESSION, "1002".into()),
            ],
        },
        ChildRequest {
            mode: "identity",
            envs: vec![
                (ENV_IDENTITY_CONFIG, config.to_string_lossy().into_owned()),
                (ENV_IDENTITY_NAME, "bob".into()),
                (ENV_KEY_SEED, "178".into()),
                (ENV_IDENTITY_COMMAND, "save".into()),
                (ENV_IDENTITY_SESSION, "1003".into()),
            ],
        },
        ChildRequest {
            mode: "identity",
            envs: vec![
                (ENV_IDENTITY_CONFIG, config.to_string_lossy().into_owned()),
                (ENV_IDENTITY_NAME, "bob".into()),
                (ENV_KEY_SEED, "178".into()),
                (ENV_IDENTITY_COMMAND, "watch".into()),
                (ENV_IDENTITY_SESSION, "1004".into()),
            ],
        },
    ];
    let results = run_concurrent(requests);
    let mut alice_nonces = Vec::new();
    for (index, records) in results.iter().enumerate() {
        let record = &records[0];
        match index {
            0 | 1 => {
                assert_eq!(
                    record.get("allowed").map(String::as_str),
                    Some("1"),
                    "{record:?}"
                );
                assert_eq!(record.get("role").map(String::as_str), Some("controller"));
                alice_nonces.push(parse_u64(record, "nonce"));
            }
            2 => {
                assert_eq!(
                    record.get("allowed").map(String::as_str),
                    Some("0"),
                    "{record:?}"
                );
                assert_eq!(
                    record.get("reason").map(String::as_str),
                    Some("capability_denied")
                );
            }
            _ => {
                assert_eq!(
                    record.get("allowed").map(String::as_str),
                    Some("1"),
                    "{record:?}"
                );
                assert_eq!(record.get("role").map(String::as_str), Some("spectator"));
            }
        }
    }
    assert_eq!(alice_nonces.len(), 2);
    // Parent continuation reserves a disjoint block after all concurrent
    // child reservations, so its nonce is strictly above every child nonce.
    let parent_authority = IdentityAuthority::new(&config, 1).expect("parent identity authority");
    let parent_key = key_from_seed(0xa1);
    let parent_request = encode_identity_request(
        &parent_key,
        IdentityCommand::Snapshot,
        "alice",
        2000,
        1,
        &encode_baseline_body(SnapshotBaseline::Full).unwrap(),
    )
    .and_then(|bytes| IdentityRequest::read_frame(&mut bytes.as_slice(), 1024 * 1024))
    .expect("parent identity request");
    let authorized = parent_authority
        .authorize(IdentityCommand::Snapshot, &parent_request, None)
        .expect("parent identity authorize");
    for child_nonce in &alice_nonces {
        assert!(
            authorized.nonce() > *child_nonce,
            "parent nonce {} must follow child nonce {child_nonce}",
            authorized.nonce()
        );
    }
    assert!(alice_key_path.exists() && bob_key_path.exists());
    assert!(config.with_extension("json.audit.json").exists());

    // Hot reload revocation across processes: bob's new process sees revoked.
    write_identity_config(&config, "controller", true);
    let revoked = identity_child_request(&config, "bob", 0xb2, "watch", 1005);
    assert_eq!(revoked[0].get("allowed").map(String::as_str), Some("0"));
    assert_eq!(
        revoked[0].get("reason").map(String::as_str),
        Some("revoked_identity")
    );
    let alice_after_revoke = identity_child_request(&config, "alice", 0xa1, "watch", 1006);
    assert_eq!(
        alice_after_revoke[0].get("allowed").map(String::as_str),
        Some("1")
    );

    // Role downgrade hot reload across processes: alice can watch but not save.
    write_identity_config(&config, "observer", false);
    let downgraded_save = identity_child_request(&config, "alice", 0xa1, "save", 1007);
    assert_eq!(
        downgraded_save[0].get("allowed").map(String::as_str),
        Some("0")
    );
    assert_eq!(
        downgraded_save[0].get("reason").map(String::as_str),
        Some("capability_denied")
    );
    let downgraded_watch = identity_child_request(&config, "alice", 0xa1, "watch", 1008);
    assert_eq!(
        downgraded_watch[0].get("allowed").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        downgraded_watch[0].get("role").map(String::as_str),
        Some("observer")
    );
}
