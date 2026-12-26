use base64::Engine as _;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use voxy_editor::{
    CharacterReplicationSnapshot, editor_component_registry, export_project_package,
};
use voxy_scene::{
    AUTHENTICATED_HEADER, AUTHENTICATED_OVERHEAD, AuthenticatedPredictionReply,
    AuthenticatedRecordKind, AuthenticatedReply, IdentityCommand, IdentityReply, IdentityWireError,
    NonceWatermark, PersistentClientEpoch, PersistentWatermark, PredictionClient, PredictionUpdate,
    ReplicationClient, ReplicationKey, SCOPED_AUTHENTICATED_CHARACTER_HEADER,
    SCOPED_AUTHENTICATED_PREDICTION_HEADER, SCOPED_AUTHENTICATED_SNAPSHOT_HEADER,
    SCOPED_UNSEQUENCED_INPUT_ACK_HEADER, SCOPED_UNSEQUENCED_INPUT_REQUEST_HEADER,
    SERVER_NONCE_BLOCK, SERVER_NONCE_BYTES, SceneDeltaStreamError, SceneDocument,
    ScopedAuthenticatedPredictionReply, ScopedAuthenticatedSnapshotReply, ScopedCommandRequest,
    ScopedPredictionReply, ScopedRequest, ScopedSnapshotReply, ServerNonceCounter,
    SnapshotBaseline, SnapshotUpdate, TickSnapshot, authenticated_prefix_u64,
    authenticated_record_overhead, certificate_fingerprint_hex, encode_baseline_body,
    encode_identity_request, persist_client_epoch, read_authenticated_record, read_scoped_record,
    state_anchor_path, verify_scoped_record_tag,
};

const MAX_BYTES: usize = 64 * 1024;
const READY_PREFIX: &str = "VOXY SERVER READY ";
const INPUT_HEADER: [u8; 5] = *b"VXSI\x01";
const SEQUENCED_INPUT_HEADER: [u8; 5] = *b"VXSI\x02";
const APPLIED_INPUT_HEADER: [u8; 5] = *b"VXSP\x01";

struct TempRoot(PathBuf);

impl TempRoot {
    fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let path = std::env::temp_dir().join(format!(
            "voxy-server-auth-{label}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Server {
    child: Child,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct RecordingReader<R> {
    inner: R,
    bytes: Vec<u8>,
}

impl<R: Read> Read for RecordingReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.inner.read(buffer)?;
        self.bytes.extend_from_slice(&buffer[..count]);
        Ok(count)
    }
}

struct RecordingStream<T> {
    inner: T,
    read: Vec<u8>,
}

impl<T: Read> Read for RecordingStream<T> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.inner.read(buffer)?;
        self.read.extend_from_slice(&buffer[..count]);
        Ok(count)
    }
}

impl<T: Write> Write for RecordingStream<T> {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.inner.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn connect(address: SocketAddr) -> io::Result<TcpStream> {
    let timeout = Duration::from_secs(5);
    let stream = TcpStream::connect_timeout(&address, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    Ok(stream)
}

fn prepare_package(root: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let source = root.join("source");
    std::fs::create_dir_all(&source)?;
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/interactive-project");
    for entry in std::fs::read_dir(fixture)? {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            std::fs::copy(entry.path(), source.join(entry.file_name()))?;
        }
    }
    let scene = source.join("main.scene.json");
    std::fs::write(
        &scene,
        std::fs::read_to_string(&scene)?.replace("sample.dismiss", "voxy.ui.hide"),
    )?;
    let package = root.join("game.vpak");
    export_project_package(&source.join("project.voxy"), &package)?;
    std::fs::remove_dir_all(source)?;
    Ok(package)
}

fn start_server(
    package: &Path,
    args: &[&str],
) -> Result<(Server, SocketAddr), Box<dyn std::error::Error>> {
    start_server_env(package, args, &[])
}

fn start_server_env(
    package: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<(Server, SocketAddr), Box<dyn std::error::Error>> {
    start_server_inner(package, args, envs, true)
}

fn start_server_strict(
    package: &Path,
    args: &[&str],
) -> Result<(Server, SocketAddr), Box<dyn std::error::Error>> {
    start_server_inner(package, args, &[], false)
}

fn start_server_strict_env(
    package: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<(Server, SocketAddr), Box<dyn std::error::Error>> {
    start_server_inner(package, args, envs, false)
}

fn start_server_inner(
    package: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
    allow_legacy: bool,
) -> Result<(Server, SocketAddr), Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_voxy_server"));
    command
        .arg(package)
        .arg("127.0.0.1:0")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if allow_legacy && !args.contains(&"--allow-legacy-v1") {
        command.arg("--allow-legacy-v1");
    }
    for (name, value) in envs {
        command.env(name, value);
    }
    let mut child = command.spawn()?;
    let stdout = child.stdout.take().ok_or("missing server stdout")?;
    let stderr = child.stderr.take().ok_or("missing server stderr")?;
    let (ready, address) = mpsc::sync_channel::<Result<SocketAddr, String>>(1);
    thread::spawn(move || {
        let mut reported = false;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(value) = line.strip_prefix(READY_PREFIX) {
                reported = true;
                let parsed = value
                    .parse::<SocketAddr>()
                    .map_err(|error| format!("invalid READY address {value}: {error}"));
                let _ = ready.send(parsed);
            }
        }
        if !reported {
            let mut error = String::new();
            let _ = BufReader::new(stderr).read_to_string(&mut error);
            let _ = ready.send(Err(format!("server exited before READY: {error}")));
        }
    });
    match address.recv_timeout(Duration::from_secs(15)) {
        Ok(Ok(address)) => Ok((Server { child }, address)),
        Ok(Err(error)) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(error.into())
        }
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(format!("server did not report READY: {error}").into())
        }
    }
}

fn failing_startup(
    package: &Path,
    args: &[&str],
) -> Result<(ExitStatus, String), Box<dyn std::error::Error>> {
    failing_startup_env(package, args, &[])
}

fn failing_startup_env(
    package: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<(ExitStatus, String), Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_voxy_server"));
    command
        .arg(package)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (name, value) in envs {
        command.env(name, value);
    }
    let mut child = command.spawn()?;
    let mut stdout = child.stdout.take().ok_or("missing server stdout")?;
    let mut stderr = child.stderr.take().ok_or("missing server stderr")?;
    let stdout_reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let stderr_reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + Duration::from_secs(15);
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("server did not exit on invalid startup arguments".into());
        }
        thread::sleep(Duration::from_millis(20));
    };
    let stdout = stdout_reader.join().map_err(|_| "stdout reader panicked")?;
    let stderr = stderr_reader.join().map_err(|_| "stderr reader panicked")?;
    Ok((status, format!("{stdout}{stderr}")))
}

fn decode_signed(
    bytes: &[u8],
    max_bytes: usize,
) -> Result<AuthenticatedReply, Box<dyn std::error::Error>> {
    let mut reader = bytes;
    Ok(AuthenticatedReply::read_frame(&mut reader, max_bytes)?)
}

fn watermark_last(
    path: &Path,
    key: &ReplicationKey,
) -> Result<Option<u64>, Box<dyn std::error::Error>> {
    Ok(PersistentWatermark::load(path, key)?.last())
}

fn auth_nonce_path(key_path: &Path) -> PathBuf {
    let mut name = key_path.as_os_str().to_os_string();
    name.push(".nonce");
    PathBuf::from(name)
}

fn first_keyed_reply_nonce(
    address: SocketAddr,
    key: &ReplicationKey,
) -> Result<u64, Box<dyn std::error::Error>> {
    let mut client = ReplicationClient::new();
    let mut stream = connect(address)?;
    client.request().write_request(&mut stream)?;
    stream.flush()?;
    let reply = AuthenticatedReply::read_frame(&mut stream, MAX_BYTES)?;
    let nonce = reply.nonce;
    client.accept_authenticated(reply, key)?;
    Ok(nonce)
}

fn wall_clock_nanos() -> Result<u64, Box<dyn std::error::Error>> {
    Ok(u64::try_from(
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
    )?)
}

fn read_client_epoch(path: &Path, key: &ReplicationKey) -> Result<u64, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let body = bytes
        .strip_prefix(b"VOXYEPOCH\x01")
        .ok_or("invalid client epoch magic")?;
    assert_eq!(body.len(), 40, "keyed client epoch length");
    let epoch_bytes: [u8; 8] = body[..8].try_into()?;
    let tag: [u8; 32] = body[8..].try_into()?;
    assert!(
        verify_scoped_record_tag(
            key,
            b"voxy.replication.client-epoch.v1",
            0,
            &[],
            &epoch_bytes,
            &tag
        ),
        "client epoch tag must verify"
    );
    Ok(u64::from_be_bytes(epoch_bytes))
}

/// Test helper: writes a complete, internally consistent anchored epoch pair
/// (`auth.epoch` + `.anchor`) under `key`, used to create a foreign-key-tagged
/// epoch file and verify foreign-key tag rejection (not just missing-anchor).
fn write_keyed_client_epoch(
    path: &Path,
    epoch: u64,
    key: &ReplicationKey,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(state_anchor_path(path));
    persist_client_epoch(path, Some(key), epoch)?;
    Ok(())
}

fn alter_payload(frame: &[u8], payload_start: usize, alter: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut payload = frame[payload_start..].to_vec();
    alter(&mut payload);
    let mut rebuilt = frame[..payload_start - 4].to_vec();
    rebuilt.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
    rebuilt.extend_from_slice(&payload);
    rebuilt
}

const SCOPED_SESSION_OFFSET: usize = 5;
const SCOPED_EPOCH_OFFSET: usize = 13;
const SCOPED_SNAPSHOT_TAG_OFFSET: usize = 29;
const SCOPED_PREDICTION_TAG_OFFSET: usize = 53;

fn empty_snapshot(tick: u64) -> Result<TickSnapshot, Box<dyn std::error::Error>> {
    Ok(TickSnapshot::from_document(
        tick,
        SceneDocument {
            version: 1,
            objects: Vec::new(),
        },
    )?)
}

fn write_scoped_snapshot_request(
    stream: &mut TcpStream,
    request: &ScopedRequest,
) -> Result<(), Box<dyn std::error::Error>> {
    request.write_snapshot_request(stream)?;
    stream.flush()?;
    Ok(())
}

fn write_scoped_prediction_request(
    stream: &mut TcpStream,
    request: &ScopedRequest,
) -> Result<(), Box<dyn std::error::Error>> {
    request.write_prediction_request(stream)?;
    stream.flush()?;
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "one integration run covers keyed full, delta, up-to-date and prediction replies"
)]
#[test]
fn keyed_server_signs_full_delta_uptodate_and_prediction_replies()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("keyed")?;
    let package = prepare_package(root.path())?;
    let key_path = root.path().join("auth.key");
    std::fs::write(&key_path, format!("{}\n", "5a".repeat(32)))?;
    let key_path_text = key_path.to_str().ok_or("non-UTF-8 key path")?;
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let wrong_key = ReplicationKey::from_bytes([0x5b; 32]);
    let (_server, address) =
        start_server(&package, &["--local-input", "--auth-key", key_path_text])?;

    let mut client = ReplicationClient::new();

    let mut stream = connect(address)?;
    client.request().write_request(&mut stream)?;
    stream.flush()?;
    let mut recording = RecordingReader {
        inner: &mut stream,
        bytes: Vec::new(),
    };
    let reply = AuthenticatedReply::read_frame(&mut recording, MAX_BYTES)?;
    let raw_full = std::mem::take(&mut recording.bytes);
    drop(recording);
    assert!(matches!(&reply.update, SnapshotUpdate::Full(_)));
    assert!(
        reply.nonce > 1_000_000_000_000_000_000,
        "nonce {} is not wall-clock seeded",
        reply.nonce
    );
    let first_nonce = reply.nonce;
    let mut highest_nonce = reply.nonce;
    client.accept_authenticated(reply, &key)?;
    assert!(client.confirmed().is_some());

    let replay = decode_signed(&raw_full, MAX_BYTES)?;
    let error = client.accept_authenticated(replay, &key).unwrap_err();
    assert!(
        error.to_string().contains("replay"),
        "unexpected replay error: {error}"
    );
    assert_eq!(client.last_nonce(), Some(first_nonce));

    let mut tampered_tag = raw_full.clone();
    tampered_tag[AUTHENTICATED_HEADER.len() + 8] ^= 0x80;
    let tampered = decode_signed(&tampered_tag, MAX_BYTES)?;
    let error = client.accept_authenticated(tampered, &key).unwrap_err();
    assert!(
        error.to_string().contains("authentication"),
        "unexpected tag error: {error}"
    );
    assert_eq!(client.last_nonce(), Some(first_nonce));

    let mut tampered_nonce = raw_full.clone();
    tampered_nonce[AUTHENTICATED_HEADER.len()] ^= 0x01;
    let tampered = decode_signed(&tampered_nonce, MAX_BYTES)?;
    assert!(client.accept_authenticated(tampered, &key).is_err());
    assert_eq!(client.last_nonce(), Some(first_nonce));

    let wrong = decode_signed(&raw_full, MAX_BYTES)?;
    let mut wrong_client = ReplicationClient::new();
    assert!(
        wrong_client
            .accept_authenticated(wrong, &wrong_key)
            .is_err()
    );
    assert!(wrong_client.confirmed().is_none());
    assert!(raw_full.len() > AUTHENTICATED_OVERHEAD);
    assert!(decode_signed(&raw_full[..raw_full.len() - 1], MAX_BYTES).is_err());
    assert!(decode_signed(&raw_full, raw_full.len() - 1).is_err());
    assert!(decode_signed(&raw_full, AUTHENTICATED_OVERHEAD).is_err());

    let altered_full = alter_payload(&raw_full, AUTHENTICATED_OVERHEAD, |payload| {
        let brace = payload.iter().position(|&byte| byte == b'{').unwrap();
        payload.insert(brace + 1, b' ');
    });
    let Err(error) = decode_signed(&altered_full, altered_full.len()) else {
        return Err("non-canonical full snapshot payload was accepted".into());
    };
    assert!(
        error.to_string().contains("canonical"),
        "unexpected full payload error: {error}"
    );

    let mut saw_up_to_date = false;
    let mut saw_delta = false;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !(saw_up_to_date && saw_delta) {
        if Instant::now() >= deadline {
            return Err("server did not produce both delta and up-to-date replies".into());
        }
        let mut stream = connect(address)?;
        client.request().write_request(&mut stream)?;
        stream.flush()?;
        let reply = AuthenticatedReply::read_frame(&mut stream, MAX_BYTES)?;
        assert!(
            reply.nonce > highest_nonce,
            "server nonce {} did not increase past {highest_nonce}",
            reply.nonce
        );
        highest_nonce = reply.nonce;
        let kind = match &reply.update {
            SnapshotUpdate::UpToDate => "unchanged",
            SnapshotUpdate::Full(_) => "full",
            SnapshotUpdate::Delta(_) => "delta",
        };
        client.accept_authenticated(reply, &key)?;
        match kind {
            "unchanged" => saw_up_to_date = true,
            "delta" => saw_delta = true,
            _ => {}
        }
        if !(saw_up_to_date && saw_delta) {
            thread::sleep(Duration::from_millis(if saw_up_to_date { 40 } else { 0 }));
        }
    }

    let mut stream = connect(address)?;
    PredictionUpdate::write_request(SnapshotBaseline::Full, &mut stream)?;
    stream.flush()?;
    let mut recording = RecordingReader {
        inner: &mut stream,
        bytes: Vec::new(),
    };
    let prediction = AuthenticatedPredictionReply::read_frame(&mut recording, MAX_BYTES)?;
    let prediction_frame = std::mem::take(&mut recording.bytes);
    drop(recording);
    assert!(
        prediction.reply.nonce > highest_nonce,
        "prediction nonce {} did not increase past {highest_nonce}",
        prediction.reply.nonce
    );
    assert_eq!(prediction.applied_sequence, 0);
    assert_eq!(prediction.applied_tick, 0);
    let state_tick = prediction.state_tick;

    let mut nested_reader = prediction_frame.as_slice();
    let nested = AuthenticatedPredictionReply::read_frame(&mut nested_reader, MAX_BYTES)?;
    let mut nested_verifier = ReplicationClient::new();
    let error = nested_verifier
        .accept_authenticated(nested.reply, &key)
        .unwrap_err();
    assert!(
        error.to_string().contains("authentication"),
        "unexpected nested-only prediction error: {error}"
    );
    assert_eq!(nested_verifier.last_nonce(), None);
    assert!(nested_verifier.confirmed().is_none());

    assert!(
        state_tick >= 1,
        "server tick did not advance before prediction"
    );
    let mut tampered_prefix = prediction_frame.clone();
    let prefix = AUTHENTICATED_HEADER.len();
    tampered_prefix[prefix..prefix + 8].copy_from_slice(&u64::MAX.to_be_bytes());
    tampered_prefix[prefix + 8..prefix + 16].copy_from_slice(&1_u64.to_be_bytes());
    let mut tampered_reader = tampered_prefix.as_slice();
    let tampered =
        AuthenticatedPredictionReply::read_frame(&mut tampered_reader, tampered_prefix.len())?;
    let mut tampered_verifier = ReplicationClient::new();
    assert!(
        tampered_verifier
            .accept_authenticated_prediction(tampered, &key)
            .is_err()
    );
    assert_eq!(tampered_verifier.last_nonce(), None);

    let altered_prediction = alter_payload(
        &prediction_frame,
        authenticated_record_overhead(AuthenticatedRecordKind::Prediction.prefix_len()),
        |payload| {
            let brace = payload.iter().position(|&byte| byte == b'{').unwrap();
            payload.insert(brace + 1, b' ');
        },
    );
    let mut altered_reader = altered_prediction.as_slice();
    let Err(error) =
        AuthenticatedPredictionReply::read_frame(&mut altered_reader, altered_prediction.len())
    else {
        return Err("non-canonical prediction payload was accepted".into());
    };
    assert!(
        error.to_string().contains("canonical"),
        "unexpected prediction payload error: {error}"
    );

    let mut verifier = ReplicationClient::new();
    verifier.accept_authenticated_prediction(prediction, &key)?;
    let predicted = verifier.confirmed().ok_or("no prediction state")?;
    assert_eq!(predicted.tick, state_tick);
    let mut replay_reader = prediction_frame.as_slice();
    let replay = AuthenticatedPredictionReply::read_frame(&mut replay_reader, MAX_BYTES)?;
    let error = verifier
        .accept_authenticated_prediction(replay, &key)
        .unwrap_err();
    assert!(
        error.to_string().contains("replay"),
        "unexpected prediction replay error: {error}"
    );

    let mut character_watermark = NonceWatermark::new();
    let mut character_stream = RecordingStream {
        inner: connect(address)?,
        read: Vec::new(),
    };
    let (sequence, applied_tick, character) = CharacterReplicationSnapshot::request_authenticated(
        &mut character_stream,
        &key,
        &mut character_watermark,
        MAX_BYTES,
    )?;
    let character_frame = std::mem::take(&mut character_stream.read);
    drop(character_stream);
    assert_eq!(sequence, 0);
    assert_eq!(applied_tick, 0);
    assert!(character.scene.tick >= state_tick);
    let character_nonce = character_watermark
        .last()
        .ok_or("missing character nonce")?;
    assert!(
        character_nonce > highest_nonce,
        "character nonce {character_nonce} did not increase past {highest_nonce}"
    );
    highest_nonce = character_nonce;
    let mut replay_reader = character_frame.as_slice();
    let error = CharacterReplicationSnapshot::accept_authenticated_reply(
        &mut replay_reader,
        &key,
        &mut character_watermark,
        MAX_BYTES,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("replay"),
        "unexpected character replay error: {error}"
    );
    let mut tampered_character = character_frame.clone();
    tampered_character[AUTHENTICATED_HEADER.len()] ^= 0x01;
    let mut tampered_reader = tampered_character.as_slice();
    let error = CharacterReplicationSnapshot::accept_authenticated_reply(
        &mut tampered_reader,
        &key,
        &mut NonceWatermark::new(),
        MAX_BYTES,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("authentication"),
        "unexpected character tamper error: {error}"
    );

    let mut stream = connect(address)?;
    let mut input = [0_u8; 14];
    input[..5].copy_from_slice(&SEQUENCED_INPUT_HEADER);
    input[5..13].copy_from_slice(&1_u64.to_be_bytes());
    input[13] = 1;
    stream.write_all(&input)?;
    stream.flush()?;
    let mut recording = RecordingReader {
        inner: &mut stream,
        bytes: Vec::new(),
    };
    let record =
        read_authenticated_record(&mut recording, AuthenticatedRecordKind::InputAck, MAX_BYTES)?;
    let input_frame = std::mem::take(&mut recording.bytes);
    drop(recording);
    assert!(record.payload.is_empty());
    assert_eq!(authenticated_prefix_u64(&record.prefix, 0)?, 1);
    assert!(
        record.nonce > highest_nonce,
        "input ack nonce {} did not increase past {highest_nonce}",
        record.nonce
    );
    highest_nonce = record.nonce;
    let mut input_watermark = NonceWatermark::new();
    input_watermark.accept_record(&key, AuthenticatedRecordKind::InputAck, &record)?;
    let mut replay_reader = input_frame.as_slice();
    let replay = read_authenticated_record(
        &mut replay_reader,
        AuthenticatedRecordKind::InputAck,
        MAX_BYTES,
    )?;
    let error = input_watermark
        .accept_record(&key, AuthenticatedRecordKind::InputAck, &replay)
        .unwrap_err();
    assert!(
        error.to_string().contains("replay"),
        "unexpected input ack replay error: {error}"
    );

    let deadline = Instant::now() + Duration::from_secs(8);
    let mut applied_watermark = NonceWatermark::new();
    loop {
        let mut stream = connect(address)?;
        stream.write_all(&APPLIED_INPUT_HEADER)?;
        stream.flush()?;
        let record = read_authenticated_record(
            &mut stream,
            AuthenticatedRecordKind::AppliedInput,
            MAX_BYTES,
        )?;
        applied_watermark.accept_record(&key, AuthenticatedRecordKind::AppliedInput, &record)?;
        assert!(record.payload.is_empty());
        assert!(
            record.nonce > highest_nonce,
            "applied nonce {} did not increase past {highest_nonce}",
            record.nonce
        );
        highest_nonce = record.nonce;
        let sequence = authenticated_prefix_u64(&record.prefix, 0)?;
        let tick = authenticated_prefix_u64(&record.prefix, 8)?;
        if sequence == 1 {
            assert!(tick > 0);
            break;
        }
        assert!(
            Instant::now() < deadline,
            "server did not apply sequenced input"
        );
        thread::sleep(Duration::from_millis(10));
    }

    let mut stream = connect(address)?;
    stream.write_all(&INPUT_HEADER)?;
    stream.write_all(&[1])?;
    stream.flush()?;
    let record = read_authenticated_record(
        &mut stream,
        AuthenticatedRecordKind::UnsequencedInputAck,
        MAX_BYTES,
    )?;
    assert!(record.prefix.is_empty());
    assert!(record.payload.is_empty());
    assert!(
        record.nonce > highest_nonce,
        "unsequenced input ack nonce {} did not increase past {highest_nonce}",
        record.nonce
    );
    let mut unsequenced_watermark = NonceWatermark::new();
    unsequenced_watermark.accept_record(
        &key,
        AuthenticatedRecordKind::UnsequencedInputAck,
        &record,
    )?;
    Ok(())
}

#[test]
fn server_without_auth_key_keeps_plain_snapshot_frames() -> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("legacy")?;
    let package = prepare_package(root.path())?;
    let (_server, address) = start_server(&package, &[])?;
    let mut client = ReplicationClient::new();
    let mut stream = connect(address)?;
    client.request().write_request(&mut stream)?;
    stream.flush()?;
    let reply = SnapshotUpdate::read_frame(&mut stream, MAX_BYTES)?;
    assert!(matches!(&reply, SnapshotUpdate::Full(_)));
    client.accept(reply)?;
    assert!(client.confirmed().is_some());
    assert_eq!(client.last_nonce(), None);
    Ok(())
}

#[test]
fn malformed_missing_or_oversized_auth_key_fails_startup() -> Result<(), Box<dyn std::error::Error>>
{
    let root = TempRoot::new("badkey")?;
    let package = prepare_package(root.path())?;

    let malformed = root.path().join("malformed.key");
    std::fs::write(&malformed, "zz".repeat(32))?;
    let malformed_text = malformed.to_str().ok_or("non-UTF-8 key path")?;
    let (status, output) =
        failing_startup(&package, &["127.0.0.1:0", "--auth-key", malformed_text])?;
    assert!(!status.success(), "malformed key unexpectedly started");
    assert!(
        !output.contains(READY_PREFIX),
        "unexpected stdout: {output}"
    );
    assert!(
        output.contains("invalid replication key file"),
        "unexpected output: {output}"
    );

    let missing = root.path().join("missing.key");
    let missing_text = missing.to_str().ok_or("non-UTF-8 key path")?;
    let (status, output) = failing_startup(&package, &["127.0.0.1:0", "--auth-key", missing_text])?;
    assert!(!status.success(), "missing key unexpectedly started");
    assert!(
        !output.contains(READY_PREFIX),
        "unexpected stdout: {output}"
    );
    assert!(
        output.contains("replication key file I/O"),
        "unexpected output: {output}"
    );

    let oversized = root.path().join("oversized.key");
    std::fs::write(&oversized, vec![b'a'; 4096])?;
    let oversized_text = oversized.to_str().ok_or("non-UTF-8 key path")?;
    let (status, output) =
        failing_startup(&package, &["127.0.0.1:0", "--auth-key", oversized_text])?;
    assert!(!status.success(), "oversized key unexpectedly started");
    assert!(
        !output.contains(READY_PREFIX),
        "unexpected stdout: {output}"
    );
    assert!(
        output.contains("key file exceeds"),
        "unexpected output: {output}"
    );
    Ok(())
}

fn run_with_timeout(
    mut command: Command,
    timeout: Duration,
) -> Result<(ExitStatus, String, String), Box<dyn std::error::Error>> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdout = child.stdout.take().ok_or("missing command stdout")?;
    let mut stderr = child.stderr.take().ok_or("missing command stderr")?;
    let stdout_reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let stderr_reader = thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("command did not finish in time".into());
        }
        thread::sleep(Duration::from_millis(20));
    };
    let stdout = stdout_reader.join().map_err(|_| "stdout reader panicked")?;
    let stderr = stderr_reader.join().map_err(|_| "stderr reader panicked")?;
    Ok((status, stdout, stderr))
}

fn remote(
    client_dir: &Path,
    address: SocketAddr,
    args: &[&str],
) -> Result<(ExitStatus, String, String), Box<dyn std::error::Error>> {
    remote_with_env(client_dir, address, args, &[])
}

fn wait_for_tick_above(
    probe_dir: &Path,
    address: SocketAddr,
    min_exclusive_tick: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let (status, stdout, stderr) = remote(probe_dir, address, &["watch", "1", "0"])?;
        assert!(status.success(), "warmup watch failed: {stderr}");
        let value: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if value["tick"].as_u64().ok_or("missing warmup tick")? > min_exclusive_tick {
            return Ok(());
        }
        assert!(
            Instant::now() < deadline,
            "server tick did not exceed {min_exclusive_tick}"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

fn remote_with_env(
    client_dir: &Path,
    address: SocketAddr,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<(ExitStatus, String, String), Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_voxy_server"));
    command
        .arg("--connect")
        .arg(address.to_string())
        .arg("server.test")
        .arg(client_dir)
        .args(args);
    for (name, value) in envs {
        command.env(name, value);
    }
    run_with_timeout(command, Duration::from_secs(20))
}

fn write_identity_key(path: &Path, seed: u8) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::write(path, format!("{seed:02x}").repeat(32))?;
    Ok(())
}

fn identity_roles() -> serde_json::Value {
    serde_json::json!({
        "controller": ["watch", "save", "send", "applied", "checkpoint", "character", "prediction", "input"],
        "spectator": ["watch", "applied", "character", "prediction"],
        "observer": ["watch"],
        "operator": ["watch", "checkpoint"],
        "sender": ["send", "input"],
    })
}

fn identity_entry(
    name: &str,
    role: &str,
    key_file: &str,
    cert_fingerprint: Option<&str>,
) -> serde_json::Value {
    let mut entry = serde_json::json!({
        "name": name,
        "role": role,
        "key_file": key_file,
    });
    if let Some(fingerprint) = cert_fingerprint {
        entry["cert_fingerprint"] = serde_json::json!(fingerprint);
    }
    entry
}

fn identity_config(identities: Vec<serde_json::Value>, revoked: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "version": 1,
        "roles": identity_roles(),
        "identities": identities,
        "revoked": revoked,
    })
}

fn write_identity_config(
    path: &Path,
    config: &serde_json::Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, serde_json::to_vec_pretty(config)?)?;
    std::fs::rename(&temporary, path)?;
    Ok(())
}

fn remote_identity(
    client_dir: &Path,
    address: SocketAddr,
    identity: &str,
    key_path: &Path,
    args: &[&str],
    envs: &[(&str, &str)],
) -> Result<(ExitStatus, String, String), Box<dyn std::error::Error>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_voxy_server"));
    command
        .arg("--connect")
        .arg(address.to_string())
        .arg("server.test")
        .arg(client_dir)
        .arg("--identity")
        .arg(identity)
        .arg("--identity-key")
        .arg(key_path)
        .args(args);
    for (name, value) in envs {
        command.env(name, value);
    }
    run_with_timeout(command, Duration::from_secs(20))
}

fn certificate_fingerprint_of(client_dir: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let pem = std::fs::read_to_string(client_dir.join("client.pem"))?;
    let body = pem
        .split("-----BEGIN CERTIFICATE-----")
        .nth(1)
        .and_then(|rest| rest.split("-----END CERTIFICATE-----").next())
        .ok_or("missing PEM certificate body")?;
    let compact: String = body.chars().filter(|ch| !ch.is_whitespace()).collect();
    let der = base64::engine::general_purpose::STANDARD.decode(compact)?;
    Ok(certificate_fingerprint_hex(&der))
}

fn identity_exchange(
    address: SocketAddr,
    key: &ReplicationKey,
    command: IdentityCommand,
    identity: &str,
    session: u64,
    epoch: u64,
    body: &[u8],
) -> std::result::Result<IdentityReply, String> {
    let request = encode_identity_request(key, command, identity, session, epoch, body)
        .map_err(|error| error.to_string())?;
    let mut stream = connect(address).map_err(|error| error.to_string())?;
    stream
        .write_all(&request)
        .and_then(|()| stream.flush())
        .map_err(|error| error.to_string())?;
    let reply = IdentityReply::read_frame(&mut stream, MAX_BYTES).map_err(|error| match error {
        IdentityWireError::Rejected(message) => message,
        other => other.to_string(),
    })?;
    if !reply.verify(key) {
        return Err("identity reply authentication failed".to_string());
    }
    Ok(reply)
}

fn identity_snapshot_body() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    Ok(encode_baseline_body(SnapshotBaseline::Full)?)
}

fn write_server_identity(
    dir: &Path,
    auth_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("ca.pem"), TEST_CA_PEM)?;
    std::fs::write(dir.join("server.pem"), TEST_SERVER_CERT_PEM)?;
    std::fs::write(dir.join("server.key"), TEST_SERVER_KEY_PEM)?;
    std::fs::write(dir.join("controller.pem"), TEST_CLIENT_CERT_PEM)?;
    if let Some(key) = auth_key {
        std::fs::write(dir.join("auth.key"), key)?;
    }
    Ok(())
}

fn write_client_identity(
    dir: &Path,
    auth_key: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("ca.pem"), TEST_CA_PEM)?;
    std::fs::write(dir.join("client.pem"), TEST_CLIENT_CERT_PEM)?;
    std::fs::write(dir.join("client.key"), TEST_CLIENT_KEY_PEM)?;
    if let Some(key) = auth_key {
        std::fs::write(dir.join("auth.key"), key)?;
    }
    Ok(())
}

const TEST_CA_PEM: &str = "\
-----BEGIN CERTIFICATE-----
MIIBdTCCARqgAwIBAgIUWgzkAK/MiBpnl8hxkw0vYg92X+4wCgYIKoZIzj0EAwIw
FzEVMBMGA1UEAwwMVm94eSB0ZXN0IENBMCAXDTI2MTIxNTAyMDIxNloYDzIxMjYx
MTIxMDIwMjE2WjAXMRUwEwYDVQQDDAxWb3h5IHRlc3QgQ0EwWTATBgcqhkjOPQIB
BggqhkjOPQMBBwNCAARy2GlxjQ3l6Dky9c9uYOz12x7NWneJ/Lwc2AQhQKxwYQUg
70R3gQIVGo2NIIBBvBxUICg6e2hgviPA7RXhyZYFo0IwQDAdBgNVHQ4EFgQUsb2R
QsqF6/zUatBYuoK3RRNOqFQwDwYDVR0TAQH/BAUwAwEB/zAOBgNVHQ8BAf8EBAMC
AQYwCgYIKoZIzj0EAwIDSQAwRgIhAJGkPvvs9UPpdrjgNur7vczwLPPYQnQafyIU
09vP/sOVAiEAjEXPDpjwTwePCrwwjEJxthl3RDX7oXxwHaOqiMd/bZo=
-----END CERTIFICATE-----
";

const TEST_SERVER_CERT_PEM: &str = "\
-----BEGIN CERTIFICATE-----
MIIBpzCCAU6gAwIBAgIBATAKBggqhkjOPQQDAjAXMRUwEwYDVQQDDAxWb3h5IHRl
c3QgQ0EwIBcNMjYxMjE1MDIwMjE2WhgPMjEyNjExMjEwMjAyMTZaMBExDzANBgNV
BAMMBnNlcnZlcjBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABCg2Mwi0UcwNwZkT
Lr59kGRLZOHZtkLrPsEE5JqEhbB4pEF3tAzbQacjGf399nbMOAZAzBgFNdbumZun
eeVr2gujgY4wgYswHQYDVR0OBBYEFK/DKxVzY41z3te5CsYhvt1iewf0MB8GA1Ud
IwQYMBaAFLG9kULKhev81GrQWLqCt0UTTqhUMAwGA1UdEwEB/wQCMAAwDgYDVR0P
AQH/BAQDAgeAMBMGA1UdJQQMMAoGCCsGAQUFBwMBMBYGA1UdEQQPMA2CC3NlcnZl
ci50ZXN0MAoGCCqGSM49BAMCA0cAMEQCICawTzcJ95CvJ9EabK8z8tMo1dXm249C
/htMOv5nBvO5AiBUpKq6zxjTA1IiBF0dLvTE5cLw5ErSwgi+YEvPitD3HQ==
-----END CERTIFICATE-----
";

const TEST_SERVER_KEY_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgN7Am3MaMDSlkg+Ke
K0LUuRTwFVyVbfybf5jx4pH9zdWhRANCAAQoNjMItFHMDcGZEy6+fZBkS2Th2bZC
6z7BBOSahIWweKRBd7QM20GnIxn9/fZ2zDgGQMwYBTXW7pmbp3nla9oL
-----END PRIVATE KEY-----
";

const TEST_CLIENT_CERT_PEM: &str = "\
-----BEGIN CERTIFICATE-----
MIIBsDCCAVagAwIBAgIBATAKBggqhkjOPQQDAjAXMRUwEwYDVQQDDAxWb3h5IHRl
c3QgQ0EwIBcNMjYxMjE1MDIwMjE3WhgPMjEyNjExMjEwMjAyMTdaMBUxEzARBgNV
BAMMCmNvbnRyb2xsZXIwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAATGKkTHOf7P
bOa/QwB8af6Q8QrXahsg4bGnlnDdCVO33JZLMMI4tfjV9HjHA+ruOEcsKN1GgtcR
greUCnfdUbxWo4GSMIGPMB0GA1UdDgQWBBQDud/C+YjpSFDa7Q51dd7SoZJ1kzAf
BgNVHSMEGDAWgBSxvZFCyoXr/NRq0Fi6grdFE06oVDAMBgNVHRMBAf8EAjAAMA4G
A1UdDwEB/wQEAwIHgDATBgNVHSUEDDAKBggrBgEFBQcDAjAaBgNVHREEEzARgg9j
b250cm9sbGVyLnRlc3QwCgYIKoZIzj0EAwIDSAAwRQIgFIRaE2cPrXfT2sTHght+
TJ1RYpA2ZeiTMD9UvnPB+OoCIQCfMPE4b9pZpQq+XQgBDkAccjeA25nUdyVZD0zG
tacDYg==
-----END CERTIFICATE-----
";

const TEST_CLIENT_KEY_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgPNfDKM0HhFLEE/mq
IYzC3qUuyAOVAYZqmxvNcuGbh/uhRANCAATGKkTHOf7PbOa/QwB8af6Q8QrXahsg
4bGnlnDdCVO33JZLMMI4tfjV9HjHA+ruOEcsKN1GgtcRgreUCnfdUbxW
-----END PRIVATE KEY-----
";

#[test]
fn keyed_client_continues_watch_session_across_server_restart_nonce_seed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("restart")?;
    let package = prepare_package(root.path())?;
    let key_path = root.path().join("auth.key");
    std::fs::write(&key_path, format!("{}\n", "5a".repeat(32)))?;
    let key_text = key_path.to_str().ok_or("non-UTF-8 key path")?;
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let nonce_path = auth_nonce_path(&key_path);
    assert!(!nonce_path.exists());
    let args = ["--local-input", "--auth-key", key_text];
    let (server, address) = start_server(&package, &args)?;
    let mut client = ReplicationClient::new();
    let mut stream = connect(address)?;
    client.request().write_request(&mut stream)?;
    stream.flush()?;
    let mut recording = RecordingReader {
        inner: &mut stream,
        bytes: Vec::new(),
    };
    let reply = AuthenticatedReply::read_frame(&mut recording, MAX_BYTES)?;
    let raw_first = std::mem::take(&mut recording.bytes);
    drop(recording);
    let first_nonce = reply.nonce;
    client.accept_authenticated(reply, &key)?;
    let tick = client.confirmed().ok_or("no confirmed state")?.tick;
    let block1 = ServerNonceCounter::read_reserved_block(&nonce_path, &key)?
        .ok_or("missing persisted server nonce block")?;
    assert_eq!(
        std::fs::metadata(&nonce_path)?.len(),
        SERVER_NONCE_BYTES as u64
    );
    assert!(first_nonce >= block1.base && first_nonce < block1.end);
    let watermark_path = root.path().join("watch.watermark");
    let mut watermark = PersistentWatermark::load(&watermark_path, &key)?;
    watermark.accept(first_nonce)?;
    drop(watermark);

    // A fresh invocation replaying the captured first frame is rejected by the
    // persisted watermark without rewriting it.
    let mut replay_watermark = PersistentWatermark::load(&watermark_path, &key)?;
    assert_eq!(replay_watermark.last(), Some(first_nonce));
    let mut replay_reader = raw_first.as_slice();
    let replay_reply = AuthenticatedReply::read_frame(&mut replay_reader, MAX_BYTES)?;
    let mut replay_client = ReplicationClient::new();
    replay_client.accept_authenticated(replay_reply, &key)?;
    let error = replay_watermark.accept(first_nonce).unwrap_err();
    assert!(
        error.to_string().contains("replay"),
        "unexpected persisted replay error: {error}"
    );
    assert_eq!(watermark_last(&watermark_path, &key)?, Some(first_nonce));
    drop(server);

    let (_server, address) = start_server(&package, &args)?;
    let wait = Duration::from_secs_f64((tick as f64 + 2.0) / 60.0);
    thread::sleep(wait.max(Duration::from_millis(40)));
    let mut stream = connect(address)?;
    client.request().write_request(&mut stream)?;
    stream.flush()?;
    let reply = AuthenticatedReply::read_frame(&mut stream, MAX_BYTES)?;
    let second_nonce = reply.nonce;
    assert!(
        reply.nonce > first_nonce,
        "restarted server nonce {} did not exceed previous {first_nonce}",
        reply.nonce
    );
    client.accept_authenticated(reply, &key)?;
    let block2 = ServerNonceCounter::read_reserved_block(&nonce_path, &key)?
        .ok_or("missing restarted server nonce block")?;
    assert!(block2.base >= block1.end);
    assert!(second_nonce >= block2.base && second_nonce < block2.end);
    let mut watermark = PersistentWatermark::load(&watermark_path, &key)?;
    watermark.accept(second_nonce)?;
    assert_eq!(watermark_last(&watermark_path, &key)?, Some(second_nonce));
    Ok(())
}

#[test]
fn server_nonce_file_absent_starts_from_wall_clock_and_restarts_advance_high_water()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("nonce-restarts")?;
    let package = prepare_package(root.path())?;
    let key_path = root.path().join("auth.key");
    std::fs::write(&key_path, format!("{}\n", "5a".repeat(32)))?;
    let key_text = key_path.to_str().ok_or("non-UTF-8 key path")?;
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let nonce_path = auth_nonce_path(&key_path);
    assert!(!nonce_path.exists());
    let args = ["--auth-key", key_text];

    let before = wall_clock_nanos()?;
    let (server, address) = start_server(&package, &args)?;
    let first = first_keyed_reply_nonce(address, &key)?;
    let after = wall_clock_nanos()?;
    assert!(
        first >= before,
        "first nonce {first} predates wall clock {before}"
    );
    assert!(
        first <= after + SERVER_NONCE_BLOCK,
        "first nonce {first} is far past wall clock {after}"
    );
    let block1 = ServerNonceCounter::read_reserved_block(&nonce_path, &key)?
        .ok_or("missing persisted server nonce block")?;
    assert_eq!(
        std::fs::metadata(&nonce_path)?.len(),
        SERVER_NONCE_BYTES as u64
    );
    assert!(block1.base <= first && first < block1.end);
    drop(server);

    let (server, address) = start_server(&package, &args)?;
    let second = first_keyed_reply_nonce(address, &key)?;
    let block2 = ServerNonceCounter::read_reserved_block(&nonce_path, &key)?
        .ok_or("missing restarted server nonce block")?;
    assert!(second > first);
    assert!(block2.base >= block1.end);
    assert!(second >= block2.base && second < block2.end);
    drop(server);

    let (server, address) = start_server(&package, &args)?;
    let third = first_keyed_reply_nonce(address, &key)?;
    let block3 = ServerNonceCounter::read_reserved_block(&nonce_path, &key)?
        .ok_or("missing third server nonce block")?;
    assert!(third > second);
    assert!(block3.base >= block2.end);
    assert!(third >= block3.base && third < block3.end);
    drop(server);
    Ok(())
}

#[test]
fn server_nonce_clock_rollback_injected_high_water_is_honored()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("nonce-rollback")?;
    let package = prepare_package(root.path())?;
    let key_path = root.path().join("auth.key");
    std::fs::write(&key_path, format!("{}\n", "5a".repeat(32)))?;
    let key_text = key_path.to_str().ok_or("non-UTF-8 key path")?;
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let nonce_path = auth_nonce_path(&key_path);
    let future = wall_clock_nanos()?
        .checked_add(10 * SERVER_NONCE_BLOCK)
        .ok_or("wall clock overflow")?;
    let seeded =
        ServerNonceCounter::load_or_reserve(&nonce_path, &key, future, SERVER_NONCE_BLOCK)?;
    let seeded_end = seeded.reserved_block().end;
    assert_eq!(seeded.reserved_block().base, future);
    drop(seeded);
    let args = ["--auth-key", key_text];

    // The wall clock is far below the injected high-water, but the first
    // served nonce must still exceed it.
    let (server, address) = start_server(&package, &args)?;
    let first = first_keyed_reply_nonce(address, &key)?;
    assert!(
        first >= seeded_end,
        "first nonce {first} did not exceed stored high-water {seeded_end}"
    );
    assert!(first > future);
    let block1 = ServerNonceCounter::read_reserved_block(&nonce_path, &key)?
        .ok_or("missing rollback server nonce block")?;
    assert!(block1.base >= seeded_end);
    assert!(first >= block1.base && first < block1.end);
    drop(server);

    // A second restart with the clock still below the stored high-water keeps
    // advancing instead of reusing the previous block.
    let (server, address) = start_server(&package, &args)?;
    let second = first_keyed_reply_nonce(address, &key)?;
    let block2 = ServerNonceCounter::read_reserved_block(&nonce_path, &key)?
        .ok_or("missing second rollback nonce block")?;
    assert!(second > first);
    assert!(block2.base >= block1.end);
    assert!(second >= block2.base && second < block2.end);
    drop(server);
    Ok(())
}

#[test]
fn invalid_or_unwritable_server_nonce_fails_before_ready() -> Result<(), Box<dyn std::error::Error>>
{
    let root = TempRoot::new("nonce-invalid")?;
    let package = prepare_package(root.path())?;
    let dir = root.path().join("keyed");
    std::fs::create_dir_all(&dir)?;
    let key_path = dir.join("auth.key");
    std::fs::write(&key_path, format!("{}\n", "5a".repeat(32)))?;
    let key_text = key_path.to_str().ok_or("non-UTF-8 key path")?;
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let other = ReplicationKey::from_bytes([0x5b; 32]);
    let nonce_path = auth_nonce_path(&key_path);
    let args = ["127.0.0.1:0", "--auth-key", key_text];
    let expect_failure = |label: &str| -> Result<(), Box<dyn std::error::Error>> {
        let (status, output) = failing_startup(&package, &args)?;
        assert!(!status.success(), "{label} unexpectedly started: {output}");
        assert!(
            !output.contains(READY_PREFIX),
            "{label} reported READY: {output}"
        );
        assert!(
            output.contains("server nonce"),
            "{label} missing nonce diagnostic: {output}"
        );
        Ok(())
    };

    std::fs::write(&nonce_path, b"corrupt")?;
    expect_failure("corrupt")?;
    assert_eq!(std::fs::read(&nonce_path)?, b"corrupt");
    std::fs::remove_file(&nonce_path)?;

    let valid = {
        let seeded =
            ServerNonceCounter::load_or_reserve(&nonce_path, &key, 100, SERVER_NONCE_BLOCK)?;
        drop(seeded);
        std::fs::read(&nonce_path)?
    };
    std::fs::write(&nonce_path, &valid[..SERVER_NONCE_BYTES - 1])?;
    expect_failure("truncated")?;
    assert_eq!(std::fs::read(&nonce_path)?.len(), SERVER_NONCE_BYTES - 1);
    let mut oversized = valid.clone();
    oversized.push(0);
    std::fs::write(&nonce_path, &oversized)?;
    expect_failure("oversized")?;
    assert_eq!(std::fs::read(&nonce_path)?, oversized);
    let mut tampered = valid;
    tampered[SERVER_NONCE_BYTES - 1] ^= 0x80;
    std::fs::write(&nonce_path, &tampered)?;
    expect_failure("tampered")?;
    assert_eq!(std::fs::read(&nonce_path)?, tampered);

    std::fs::remove_file(&nonce_path)?;
    let _ = std::fs::remove_file(state_anchor_path(&nonce_path));
    ServerNonceCounter::load_or_reserve(&nonce_path, &other, 100, SERVER_NONCE_BLOCK)?;
    let wrong_key_bytes = std::fs::read(&nonce_path)?;
    expect_failure("wrong key")?;
    assert_eq!(std::fs::read(&nonce_path)?, wrong_key_bytes);

    std::fs::remove_file(&nonce_path)?;
    let _ = std::fs::remove_file(state_anchor_path(&nonce_path));
    std::fs::create_dir(&nonce_path)?;
    expect_failure("directory")?;
    std::fs::remove_dir(&nonce_path)?;

    let lock_path = {
        let mut name = nonce_path.as_os_str().to_os_string();
        name.push(".lock");
        PathBuf::from(name)
    };
    std::fs::create_dir(&lock_path)?;
    expect_failure("lock busy")?;
    std::fs::remove_dir(&lock_path)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let readonly = root.path().join("readonly-key");
        std::fs::create_dir_all(&readonly)?;
        let readonly_key = readonly.join("auth.key");
        std::fs::write(&readonly_key, format!("{}\n", "5a".repeat(32)))?;
        let readonly_key_text = readonly_key.to_str().ok_or("non-UTF-8 key path")?;
        std::fs::set_permissions(&readonly, std::fs::Permissions::from_mode(0o555))?;
        let enforced = std::fs::write(readonly.join(".probe"), b"x").is_err();
        if enforced {
            let (status, output) =
                failing_startup(&package, &["127.0.0.1:0", "--auth-key", readonly_key_text])?;
            assert!(
                !status.success(),
                "read-only nonce directory unexpectedly started: {output}"
            );
            assert!(
                !output.contains(READY_PREFIX),
                "read-only nonce directory reported READY: {output}"
            );
            assert!(
                output.contains("server nonce"),
                "missing nonce write diagnostic: {output}"
            );
        }
        let _ = std::fs::remove_file(readonly.join(".probe"));
        std::fs::set_permissions(&readonly, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[expect(
    clippy::too_many_lines,
    reason = "end-to-end TLS run covers keyed remote commands, persistent watermarks, restart and corrupt-state failures"
)]
#[test]
fn tls_keyed_remote_commands_verify_authenticated_replies() -> Result<(), Box<dyn std::error::Error>>
{
    let root = TempRoot::new("tls-keyed")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let wrong_key_hex = "5b".repeat(32);
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, Some(&key_hex))?;
    let malformed_dir = root.path().join("tls-server-bad-key");
    write_server_identity(&malformed_dir, Some(&"zz".repeat(32)))?;
    let malformed_text = malformed_dir.to_str().ok_or("non-UTF-8 dir path")?;
    let (status, output) = failing_startup(&package, &["127.0.0.1:0", "--tls", malformed_text])?;
    assert!(
        !status.success(),
        "malformed TLS auth.key unexpectedly started"
    );
    assert!(!output.contains(READY_PREFIX));
    assert!(
        output.contains("invalid replication key file"),
        "unexpected TLS key error: {output}"
    );
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, Some(&key_hex))?;
    let wrong_dir = root.path().join("tls-client-wrong");
    write_client_identity(&wrong_dir, Some(&wrong_key_hex))?;
    let legacy_client_dir = root.path().join("tls-client-no-key");
    write_client_identity(&legacy_client_dir, None)?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let tls_nonce_path = server_dir.join("auth.nonce");
    assert!(!tls_nonce_path.exists());
    let (server, address) = start_server(&package, &["--tls", server_dir_text])?;
    let first_nonce_block = ServerNonceCounter::read_reserved_block(&tls_nonce_path, &key)?
        .ok_or("missing TLS server nonce block")?;
    assert_eq!(
        std::fs::metadata(&tls_nonce_path)?.len(),
        SERVER_NONCE_BYTES as u64
    );
    assert!(first_nonce_block.base < first_nonce_block.end);
    let watermark_path = client_dir.join("auth.watermark");
    assert!(!watermark_path.exists());

    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "2", "10"])?;
    assert!(status.success(), "keyed watch failed: {stderr}");
    let watches: Vec<serde_json::Value> = stdout
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    assert_eq!(watches.len(), 2);
    assert_eq!(watches[0]["kind"], "full");
    assert!(watches[0]["tick"].as_u64().is_some());
    let after_watch = watermark_last(&watermark_path, &key)?.ok_or("missing watch watermark")?;
    assert!(after_watch > 0);

    // A second watch process continues from the persisted watermark.
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(status.success(), "second keyed watch failed: {stderr}");
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    let after_second_watch =
        watermark_last(&watermark_path, &key)?.ok_or("missing second watch watermark")?;
    assert!(after_second_watch > after_watch);

    let (status, stdout, stderr) = remote(&client_dir, address, &["send", "1", "right"])?;
    assert!(status.success(), "keyed send failed: {stderr}");
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 1);
    let after_send = watermark_last(&watermark_path, &key)?.ok_or("missing send watermark")?;
    assert!(after_send > after_second_watch);

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote(&client_dir, address, &["applied"])?;
        assert!(status.success(), "keyed applied failed: {stderr}");
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 1 {
            assert!(applied["applied"].as_u64().ok_or("missing applied tick")? > 0);
            break;
        }
        assert!(
            Instant::now() < deadline,
            "server did not apply keyed input"
        );
        thread::sleep(Duration::from_millis(20));
    }
    let after_applied =
        watermark_last(&watermark_path, &key)?.ok_or("missing applied watermark")?;
    assert!(after_applied > after_send);

    let slot_path = root.path().join("keyed.slot");
    let slot_text = slot_path.to_str().ok_or("non-UTF-8 slot path")?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["save", slot_text])?;
    assert!(status.success(), "keyed save failed: {stderr}");
    let saved: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(saved["tick"].as_u64().is_some());
    assert!(saved["blake3"].as_str().is_some());
    assert!(std::fs::metadata(&slot_path)?.len() > 0);
    let after_save = watermark_last(&watermark_path, &key)?.ok_or("missing save watermark")?;
    assert!(after_save > after_applied);

    let second_slot = root.path().join("keyed-second.slot");
    let second_slot_text = second_slot.to_str().ok_or("non-UTF-8 slot path")?;
    let (status, _stdout, stderr) = remote(&client_dir, address, &["save", second_slot_text])?;
    assert!(status.success(), "second keyed save failed: {stderr}");
    assert!(second_slot.exists());
    let after_second_save =
        watermark_last(&watermark_path, &key)?.ok_or("missing second save watermark")?;
    assert!(after_second_save > after_save);

    // A restarted server's higher wall-clock nonce is accepted by a fresh
    // remote invocation continuing from the persisted watermark.
    drop(server);
    let (_server, address) = start_server(&package, &["--tls", server_dir_text])?;
    let restarted_nonce_block = ServerNonceCounter::read_reserved_block(&tls_nonce_path, &key)?
        .ok_or("missing restarted TLS server nonce block")?;
    assert!(restarted_nonce_block.base >= first_nonce_block.end);
    assert!(restarted_nonce_block.end > restarted_nonce_block.base);
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        status.success(),
        "keyed watch after server restart failed: {stderr}"
    );
    let restarted_watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(restarted_watch["tick"].as_u64().is_some());
    let after_restart =
        watermark_last(&watermark_path, &key)?.ok_or("missing post-restart watermark")?;
    assert!(after_restart > after_second_save);

    // Explicit legacy v1 mode still verifies keyed legacy replies against the
    // same keyed server.
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(
        status.success(),
        "legacy keyed remote watch failed: {stderr}"
    );
    let legacy_watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(legacy_watch["tick"].as_u64().is_some());
    let after_legacy_watch =
        watermark_last(&watermark_path, &key)?.ok_or("missing legacy-watch watermark")?;
    assert!(after_legacy_watch > after_restart);

    // Corrupt persisted watermark fails closed before any reply is accepted or
    // any save file is written.
    std::fs::write(&watermark_path, b"corrupt watermark")?;
    let corrupt_slot = root.path().join("corrupt-watermark.slot");
    let corrupt_slot_text = corrupt_slot.to_str().ok_or("non-UTF-8 slot path")?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["save", corrupt_slot_text])?;
    assert!(
        !status.success(),
        "save with corrupt watermark unexpectedly succeeded: {stdout}"
    );
    assert!(
        stderr.contains("watermark"),
        "unexpected corrupt watermark error: {stderr}"
    );
    assert!(
        !corrupt_slot.exists(),
        "corrupt watermark must fail before writing a save file"
    );
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "watch with corrupt watermark unexpectedly succeeded: {stdout}"
    );
    assert!(
        stderr.contains("watermark"),
        "unexpected corrupt watch error: {stderr}"
    );
    let (status, stdout, stderr) = remote(&client_dir, address, &["send", "2", "right"])?;
    assert!(
        !status.success(),
        "send with corrupt watermark unexpectedly succeeded: {stdout}"
    );
    assert!(
        stderr.contains("watermark"),
        "unexpected corrupt send error: {stderr}"
    );
    assert_eq!(
        std::fs::read(&watermark_path)?,
        b"corrupt watermark",
        "failed commands must not rewrite a corrupt watermark"
    );
    std::fs::remove_file(&watermark_path)?;
    std::fs::create_dir(&watermark_path)?;
    let directory_slot = root.path().join("directory-watermark.slot");
    let directory_slot_text = directory_slot.to_str().ok_or("non-UTF-8 slot path")?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["save", directory_slot_text])?;
    assert!(
        !status.success(),
        "save with directory watermark unexpectedly succeeded: {stdout}"
    );
    assert!(
        stderr.contains("watermark"),
        "unexpected directory watermark error: {stderr}"
    );
    assert!(
        !directory_slot.exists(),
        "unwritable watermark must fail before writing a save file"
    );
    std::fs::remove_dir(&watermark_path)?;

    let (status, stdout, stderr) = remote(&wrong_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "wrong-key watch unexpectedly succeeded: {stdout}"
    );
    assert!(
        stderr.contains("authentication") || stderr.contains("replication"),
        "unexpected wrong-key error: {stderr}"
    );
    let wrong_slot = root.path().join("wrong-key.slot");
    let wrong_slot_text = wrong_slot.to_str().ok_or("non-UTF-8 slot path")?;
    let (status, stdout, stderr) = remote(&wrong_dir, address, &["save", wrong_slot_text])?;
    assert!(
        !status.success(),
        "wrong-key save unexpectedly succeeded: {stdout}"
    );
    assert!(!wrong_slot.exists(), "wrong-key save created a slot file");
    assert!(!stderr.is_empty(), "missing wrong-key save diagnostic");
    assert!(
        !wrong_dir.join("auth.watermark").exists(),
        "rejected wrong-key commands must not create a watermark"
    );

    let (status, stdout, stderr) = remote(&legacy_client_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "legacy watch against keyed server unexpectedly succeeded: {stdout}"
    );
    assert!(!stderr.is_empty(), "missing legacy mismatch diagnostic");
    assert!(
        !legacy_client_dir.join("auth.watermark").exists(),
        "legacy client against a keyed server must not create a watermark"
    );
    Ok(())
}

#[test]
fn tls_invalid_auth_nonce_fails_before_ready() -> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("tls-bad-nonce")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, Some(&key_hex))?;
    let nonce_path = server_dir.join("auth.nonce");
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 dir path")?;

    std::fs::write(&nonce_path, b"corrupt")?;
    let (status, output) = failing_startup(&package, &["127.0.0.1:0", "--tls", server_dir_text])?;
    assert!(
        !status.success(),
        "TLS server with corrupt auth.nonce unexpectedly started: {output}"
    );
    assert!(!output.contains(READY_PREFIX));
    assert!(
        output.contains("server nonce"),
        "unexpected TLS corrupt-nonce error: {output}"
    );
    assert_eq!(std::fs::read(&nonce_path)?, b"corrupt");

    std::fs::remove_file(&nonce_path)?;
    let other = ReplicationKey::from_bytes([0x5b; 32]);
    let seeded = ServerNonceCounter::load_or_reserve(&nonce_path, &other, 100, SERVER_NONCE_BLOCK)?;
    drop(seeded);
    let wrong_key = std::fs::read(&nonce_path)?;
    let (status, output) = failing_startup(&package, &["127.0.0.1:0", "--tls", server_dir_text])?;
    assert!(
        !status.success(),
        "TLS server with wrong-key auth.nonce unexpectedly started: {output}"
    );
    assert!(!output.contains(READY_PREFIX));
    assert!(
        output.contains("server nonce"),
        "unexpected TLS wrong-key nonce error: {output}"
    );
    assert_eq!(std::fs::read(&nonce_path)?, wrong_key);
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one TLS legacy compatibility scenario covers scoped/legacy commands and corrupt auth.epoch fallback"
)]
fn tls_legacy_remote_commands_without_key_stay_compatible() -> Result<(), Box<dyn std::error::Error>>
{
    let root = TempRoot::new("tls-legacy")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, None)?;
    let legacy_nonce = server_dir.join("auth.nonce");
    std::fs::write(&legacy_nonce, b"legacy server ignores this file")?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, None)?;
    let legacy_watermark = client_dir.join("auth.watermark");
    std::fs::write(&legacy_watermark, b"legacy client ignores this file")?;
    let keyed_client_dir = root.path().join("tls-client-keyed");
    write_client_identity(&keyed_client_dir, Some(&key_hex))?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let (_server, address) = start_server(&package, &["--tls", server_dir_text])?;

    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(status.success(), "legacy watch failed: {stderr}");
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(watch["kind"], "full");

    // Explicit legacy v1 mode keeps working against the scoped-capable server.
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(status.success(), "legacy-mode watch failed: {stderr}");
    let legacy_watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(legacy_watch["tick"].as_u64().is_some());

    let (status, stdout, stderr) = remote(&client_dir, address, &["send", "1", "jump"])?;
    assert!(status.success(), "legacy send failed: {stderr}");
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 1);

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote(&client_dir, address, &["applied"])?;
        assert!(status.success(), "legacy applied failed: {stderr}");
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 1 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "server did not apply legacy input"
        );
        thread::sleep(Duration::from_millis(20));
    }

    let slot_path = root.path().join("legacy.slot");
    let slot_text = slot_path.to_str().ok_or("non-UTF-8 slot path")?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["save", slot_text])?;
    assert!(status.success(), "legacy save failed: {stderr}");
    let saved: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(saved["blake3"].as_str().is_some());
    assert!(std::fs::metadata(&slot_path)?.len() > 0);

    let (status, stdout, stderr) = remote(&keyed_client_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "keyed watch against legacy server unexpectedly succeeded: {stdout}"
    );
    assert!(!stderr.is_empty(), "missing keyed mismatch diagnostic");
    assert_eq!(
        std::fs::read(&legacy_watermark)?,
        b"legacy client ignores this file",
        "legacy commands must not touch auth.watermark"
    );
    assert!(
        !keyed_client_dir.join("auth.watermark").exists(),
        "rejected keyed watch against a legacy server must not create a watermark"
    );
    assert_eq!(
        std::fs::read(&legacy_nonce)?,
        b"legacy server ignores this file",
        "legacy server must not touch auth.nonce"
    );

    // A corrupt unkeyed auth.epoch must not break legacy fallback commands;
    // scoped commands still fail closed.
    let epoch_path = client_dir.join("auth.epoch");
    std::fs::write(&epoch_path, b"corrupt unkeyed epoch")?;
    let corrupt_epoch = std::fs::read(&epoch_path)?;
    let corrupt_slot = root.path().join("legacy-corrupt-epoch.slot");
    for (args, check_slot) in [
        (vec!["watch", "1", "0"], false),
        (vec!["save", corrupt_slot.to_str().unwrap()], true),
    ] {
        let (status, stdout, stderr) =
            remote_with_env(&client_dir, address, &args, &[("VOXY_CLIENT_LEGACY", "1")])?;
        assert!(
            status.success(),
            "legacy fallback with corrupt epoch failed: {stderr}"
        );
        assert!(!stdout.trim().is_empty());
        if check_slot {
            assert!(corrupt_slot.exists());
        }
        assert_eq!(std::fs::read(&epoch_path)?, corrupt_epoch);
    }
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "scoped watch with corrupt unkeyed epoch unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(stderr.contains("epoch"), "{stderr}");
    assert_eq!(std::fs::read(&epoch_path)?, corrupt_epoch);
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one production-server run covers scoped unkeyed full, prediction, epoch mismatch, stale-epoch residual, wrong-session, zero/future rejection and legacy v1 compatibility"
)]
fn scoped_unkeyed_server_snapshot_prediction_legacy_and_epoch_contract()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("scoped-unkeyed")?;
    let package = prepare_package(root.path())?;
    let (_server, address) = start_server(&package, &["--local-input", "--epoch", "11"])?;

    let mut client = ReplicationClient::new();
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    let reply = ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(reply.session_id, client.session_id());
    assert_eq!(reply.epoch, 11);
    assert!(matches!(reply.update, SnapshotUpdate::Full(_)));
    client.accept_scoped(reply)?;

    // Same-epoch scoped baseline requests use delta/up-to-date rather than
    // always returning a full snapshot.
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    let reply = ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(reply.epoch, 11);
    assert_eq!(reply.session_id, client.session_id());
    assert!(
        !matches!(reply.update, SnapshotUpdate::Full(_)),
        "same-epoch scoped baseline request unexpectedly returned full"
    );
    client.accept_scoped(reply)?;
    let tick = client
        .confirmed()
        .ok_or("missing scoped confirmed state after delta")?
        .tick;

    // Legacy v1 clients still work against the same scoped-capable server.
    let mut legacy = ReplicationClient::new();
    let mut stream = connect(address)?;
    legacy.request().write_request(&mut stream)?;
    stream.flush()?;
    let legacy_reply = SnapshotUpdate::read_frame(&mut stream, MAX_BYTES)?;
    assert!(matches!(legacy_reply, SnapshotUpdate::Full(_)));
    legacy.accept(legacy_reply)?;
    assert!(legacy.confirmed().is_some());

    // Scoped unkeyed prediction echoes session/epoch and accepts through the
    // scoped prediction client.
    let registry = editor_component_registry()?;
    let mut predictor = PredictionClient::new();
    let mut stream = connect(address)?;
    write_scoped_prediction_request(&mut stream, &predictor.request_scoped())?;
    let prediction = ScopedPredictionReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(prediction.session_id, predictor.session_id());
    assert_eq!(prediction.epoch, 11);
    let prediction_tick = prediction.state_tick;
    assert!(prediction_tick >= tick);
    predictor
        .accept_scoped_reply(&registry, 512, prediction)?
        .ok_or("missing scoped prediction scene")?;
    assert_eq!(predictor.epoch(), 11);
    assert_eq!(
        predictor.confirmed_state().map(|(tick, _)| tick),
        Some(prediction_tick)
    );

    // Epoch mismatch forces a full snapshot even though the confirmed baseline
    // tick is still retained in server history.
    let confirmed = client.confirmed().ok_or("missing state")?;
    let resync_base_tick = confirmed.tick;
    let old_epoch_request = ScopedRequest {
        session_id: client.session_id(),
        epoch: 10,
        baseline: SnapshotBaseline::Confirmed {
            tick: resync_base_tick,
            state_crc32c: confirmed.state_crc32c,
        },
    };
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &old_epoch_request)?;
    let reply = ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(reply.epoch, 11);
    assert!(matches!(reply.update, SnapshotUpdate::Full(_)));
    client.accept_scoped(reply)?;
    assert_eq!(client.epoch(), 11);
    // The epoch-11 full resync carries the server's current tick, which may
    // have advanced by one step since the tick-0 baseline on a loaded runner.
    // From here on confirmed_tick is the post-resync confirmed state to keep.
    let confirmed_tick = client
        .confirmed()
        .ok_or("missing confirmed state after epoch-11 resync")?
        .tick;

    // Residual regression: an old-epoch frame with a much higher tick is
    // rejected client-side and leaves state/epoch untouched.
    let stale = ScopedSnapshotReply {
        session_id: client.session_id(),
        epoch: 10,
        update: SnapshotUpdate::Full(std::borrow::Cow::Owned(empty_snapshot(100)?)),
    };
    let mut stale_bytes = Vec::new();
    stale.write_frame(&mut stale_bytes, MAX_BYTES)?;
    let error = client
        .accept_scoped_frame(&mut stale_bytes.as_slice(), MAX_BYTES)
        .unwrap_err();
    assert!(error.to_string().contains("stale server epoch"), "{error}");
    assert_eq!(client.epoch(), 11);
    assert_eq!(
        client.confirmed().map(|snapshot| snapshot.tick),
        Some(confirmed_tick)
    );

    // Wrong-session frame is rejected without state movement.
    let wrong_session = ScopedSnapshotReply {
        session_id: client.session_id().wrapping_add(1),
        epoch: 11,
        update: SnapshotUpdate::Full(std::borrow::Cow::Owned(empty_snapshot(100)?)),
    };
    let mut wrong_bytes = Vec::new();
    wrong_session.write_frame(&mut wrong_bytes, MAX_BYTES)?;
    let error = client
        .accept_scoped_frame(&mut wrong_bytes.as_slice(), MAX_BYTES)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert_eq!(
        client.confirmed().map(|snapshot| snapshot.tick),
        Some(confirmed_tick)
    );

    // Zero session and future client epoch requests are rejected by the server.
    let zero_session = ScopedRequest {
        session_id: 0,
        epoch: 11,
        baseline: SnapshotBaseline::Full,
    };
    let mut stream = connect(address)?;
    zero_session.write_snapshot_request(&mut stream)?;
    stream.flush()?;
    assert!(ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES).is_err());
    let future_epoch = ScopedRequest {
        session_id: client.session_id(),
        epoch: 12,
        baseline: SnapshotBaseline::Full,
    };
    let mut stream = connect(address)?;
    future_epoch.write_snapshot_request(&mut stream)?;
    stream.flush()?;
    assert!(ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES).is_err());

    // A restarted/older server instance with epoch 10 rejects the epoch-11
    // client instead of serving a stale old-epoch frame.
    let (_older_server, older_address) = start_server(&package, &["--epoch", "10"])?;
    let mut stream = connect(older_address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    assert!(ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES).is_err());
    assert_eq!(client.epoch(), 11);
    assert_eq!(
        client.confirmed().map(|snapshot| snapshot.tick),
        Some(confirmed_tick)
    );

    // Legacy prediction framing on the same server remains byte-compatible.
    let mut stream = connect(address)?;
    PredictionUpdate::write_request(SnapshotBaseline::Full, &mut stream)?;
    stream.flush()?;
    let prediction = PredictionUpdate::read_frame(&mut stream, MAX_BYTES)?;
    assert!(matches!(prediction.update, SnapshotUpdate::Full(_)));

    // Scoped unsequenced input uses the scoped request/ack headers.
    let mut stream = connect(address)?;
    stream.write_all(&SCOPED_UNSEQUENCED_INPUT_REQUEST_HEADER)?;
    ScopedCommandRequest {
        session_id: client.session_id(),
        epoch: 11,
    }
    .write(&mut stream)?;
    stream.write_all(&[0])?;
    stream.flush()?;
    let mut header = [0; 5];
    stream.read_exact(&mut header)?;
    assert_eq!(header, SCOPED_UNSEQUENCED_INPUT_ACK_HEADER);
    let ack_scope = ScopedCommandRequest::read(&mut stream)?;
    assert_eq!(ack_scope.session_id, client.session_id());
    assert_eq!(ack_scope.epoch, 11);
    Ok(())
}

#[test]
fn scoped_session_binding_rejects_wrong_and_zero_sessions() -> Result<(), Box<dyn std::error::Error>>
{
    let root = TempRoot::new("scoped-session")?;
    let package = prepare_package(root.path())?;
    let (_server, address) = start_server(
        &package,
        &["--local-input", "--epoch", "5", "--session", "4242"],
    )?;

    let mut client = ReplicationClient::with_session(4242)?;
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    let reply = ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(reply.session_id, 4242);
    assert_eq!(reply.epoch, 5);
    client.accept_scoped(reply)?;

    let wrong = ReplicationClient::with_session(7)?;
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &wrong.request_scoped())?;
    assert!(ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES).is_err());

    let zero = ScopedRequest {
        session_id: 0,
        epoch: 5,
        baseline: SnapshotBaseline::Full,
    };
    let mut stream = connect(address)?;
    zero.write_snapshot_request(&mut stream)?;
    stream.flush()?;
    assert!(ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES).is_err());

    // Session binding applies only to scoped frames; legacy v1 clients keep
    // working.
    let mut legacy = ReplicationClient::new();
    let mut stream = connect(address)?;
    legacy.request().write_request(&mut stream)?;
    stream.flush()?;
    legacy.accept(SnapshotUpdate::read_frame(&mut stream, MAX_BYTES)?)?;
    assert!(legacy.confirmed().is_some());
    Ok(())
}

#[test]
fn scoped_epoch_and_session_flag_env_validation() -> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("scoped-flags")?;
    let package = prepare_package(root.path())?;

    let (_env_server, env_address) =
        start_server_env(&package, &["--local-input"], &[("VOXY_SERVER_EPOCH", "77")])?;
    let mut client = ReplicationClient::new();
    let mut stream = connect(env_address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    let reply = ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(reply.epoch, 77);
    client.accept_scoped(reply)?;

    // Explicit flags override environment values.
    let (_flag_server, flag_address) = start_server_env(
        &package,
        &["--local-input", "--epoch", "78", "--session", "99"],
        &[("VOXY_SERVER_EPOCH", "77"), ("VOXY_SERVER_SESSION", "100")],
    )?;
    let mut client = ReplicationClient::with_session(99)?;
    let mut stream = connect(flag_address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    let reply = ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(reply.epoch, 78);
    assert_eq!(reply.session_id, 99);
    client.accept_scoped(reply)?;

    let (_default_server, default_address) = start_server(&package, &["--local-input"])?;
    let mut default_client = ReplicationClient::new();
    let mut stream = connect(default_address)?;
    write_scoped_snapshot_request(&mut stream, &default_client.request_scoped())?;
    let reply = ScopedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    let default_epoch = reply.epoch;
    assert_ne!(default_epoch, 0, "default unkeyed epoch must be nonzero");
    default_client.accept_scoped(reply)?;
    assert_eq!(default_client.epoch(), default_epoch);

    for (args, envs, label) in [
        (
            &["127.0.0.1:0", "--epoch", "0"][..],
            &[][..],
            "flag epoch zero",
        ),
        (
            &["127.0.0.1:0", "--epoch", "not-a-number"][..],
            &[][..],
            "flag epoch text",
        ),
        (
            &["127.0.0.1:0", "--epoch", "1", "--epoch", "2"][..],
            &[][..],
            "duplicate epoch flag",
        ),
        (
            &["127.0.0.1:0", "--session", "0"][..],
            &[][..],
            "flag session zero",
        ),
        (
            &["127.0.0.1:0"][..],
            &[("VOXY_SERVER_EPOCH", "0")][..],
            "env epoch zero",
        ),
        (
            &["127.0.0.1:0"][..],
            &[("VOXY_SERVER_EPOCH", "abc")][..],
            "env epoch text",
        ),
        (
            &["127.0.0.1:0"][..],
            &[("VOXY_SERVER_SESSION", "0")][..],
            "env session zero",
        ),
    ] {
        let (status, output) = failing_startup_env(&package, args, envs)?;
        assert!(!status.success(), "{label} unexpectedly started: {output}");
        assert!(!output.contains(READY_PREFIX), "{label} reported READY");
    }
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one keyed production-server run covers scoped authenticated snapshot/prediction, tamper/replay/wrong-session/wrong-key and legacy v1 compatibility"
)]
fn scoped_keyed_server_snapshot_prediction_and_auth_contract()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("scoped-keyed")?;
    let package = prepare_package(root.path())?;
    let key_path = root.path().join("auth.key");
    std::fs::write(&key_path, format!("{}\n", "5a".repeat(32)))?;
    let key_path_text = key_path.to_str().ok_or("non-UTF-8 key path")?;
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let wrong_key = ReplicationKey::from_bytes([0x5b; 32]);
    let (_server, address) = start_server(
        &package,
        &[
            "--local-input",
            "--auth-key",
            key_path_text,
            "--epoch",
            "21",
        ],
    )?;

    let mut client = ReplicationClient::new();
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    let mut recording = RecordingReader {
        inner: &mut stream,
        bytes: Vec::new(),
    };
    let reply = ScopedAuthenticatedSnapshotReply::read_frame(&mut recording, MAX_BYTES)?;
    let raw_full = std::mem::take(&mut recording.bytes);
    drop(recording);
    assert!(raw_full.starts_with(&SCOPED_AUTHENTICATED_SNAPSHOT_HEADER));
    assert_eq!(reply.session_id, client.session_id());
    assert_eq!(reply.epoch, 21);
    assert!(matches!(reply.update, SnapshotUpdate::Full(_)));
    let nonce = reply.nonce;
    client.accept_authenticated_scoped(reply, &key)?;
    let confirmed_tick = client.confirmed().ok_or("missing keyed scoped state")?.tick;
    assert_eq!(client.epoch(), 21);
    assert_eq!(client.last_nonce(), Some(nonce));

    let replay = ScopedAuthenticatedSnapshotReply::read_frame(&mut raw_full.as_slice(), MAX_BYTES)?;
    let error = client
        .accept_authenticated_scoped(replay, &key)
        .unwrap_err();
    assert!(error.to_string().contains("replay"), "{error}");
    assert_eq!(client.last_nonce(), Some(nonce));

    for (offset, label) in [
        (SCOPED_SESSION_OFFSET, "session"),
        (SCOPED_EPOCH_OFFSET, "epoch"),
        (SCOPED_SNAPSHOT_TAG_OFFSET, "tag"),
    ] {
        let mut tampered = raw_full.clone();
        tampered[offset] ^= 0x40;
        let frame =
            ScopedAuthenticatedSnapshotReply::read_frame(&mut tampered.as_slice(), MAX_BYTES)?;
        let error = client.accept_authenticated_scoped(frame, &key).unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "{label} tamper must fail authentication: {error}"
        );
        assert_eq!(client.last_nonce(), Some(nonce));
        assert_eq!(client.epoch(), 21);
        assert_eq!(
            client.confirmed().map(|snapshot| snapshot.tick),
            Some(confirmed_tick)
        );
    }

    let wrong = ScopedAuthenticatedSnapshotReply::read_frame(&mut raw_full.as_slice(), MAX_BYTES)?;
    let mut wrong_client = ReplicationClient::new();
    assert!(
        wrong_client
            .accept_authenticated_scoped(wrong, &wrong_key)
            .is_err()
    );
    assert!(wrong_client.confirmed().is_none());

    // A correctly signed reply for another session is rejected by session id.
    let wrong_session_request = ScopedRequest {
        session_id: client.session_id().wrapping_add(1),
        epoch: 21,
        baseline: SnapshotBaseline::Full,
    };
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &wrong_session_request)?;
    let wrong_session = ScopedAuthenticatedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(wrong_session.session_id, wrong_session_request.session_id);
    let error = client
        .accept_authenticated_scoped(wrong_session, &key)
        .unwrap_err();
    assert!(error.to_string().contains("session mismatch"), "{error}");
    assert_eq!(client.last_nonce(), Some(nonce));
    assert_eq!(
        client.confirmed().map(|snapshot| snapshot.tick),
        Some(confirmed_tick)
    );

    // An older client epoch forces a full authenticated snapshot even when the
    // baseline tick is retained.
    let confirmed = client.confirmed().ok_or("missing keyed state")?;
    let mismatch_request = ScopedRequest {
        session_id: client.session_id(),
        epoch: 20,
        baseline: SnapshotBaseline::Confirmed {
            tick: confirmed_tick,
            state_crc32c: confirmed.state_crc32c,
        },
    };
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &mismatch_request)?;
    let mutated = ScopedAuthenticatedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert_eq!(mutated.epoch, 21);
    assert!(matches!(mutated.update, SnapshotUpdate::Full(_)));
    client.accept_authenticated_scoped(mutated, &key)?;
    assert_eq!(client.epoch(), 21);
    assert!(client.last_nonce().is_some_and(|nonce| nonce > 0));

    // Scoped authenticated prediction over the production server.
    let registry = editor_component_registry()?;
    let mut predictor = voxy_scene::AuthenticatedPredictionClient::new(key.clone());
    let mut stream = connect(address)?;
    write_scoped_prediction_request(&mut stream, &predictor.request_scoped())?;
    let mut recording = RecordingReader {
        inner: &mut stream,
        bytes: Vec::new(),
    };
    let prediction = ScopedAuthenticatedPredictionReply::read_frame(&mut recording, MAX_BYTES)?;
    let raw_prediction = std::mem::take(&mut recording.bytes);
    drop(recording);
    assert!(raw_prediction.starts_with(&SCOPED_AUTHENTICATED_PREDICTION_HEADER));
    assert_eq!(prediction.session_id, predictor.session_id());
    assert_eq!(prediction.epoch, 21);
    let prediction_nonce = prediction.nonce;
    let prediction_tick = prediction.state_tick;
    assert!(prediction_tick >= confirmed_tick);
    predictor
        .accept_scoped_prediction(prediction, &registry, 512)?
        .ok_or("missing keyed scoped prediction scene")?;
    assert_eq!(predictor.epoch(), 21);
    assert_eq!(predictor.last_nonce(), Some(prediction_nonce));
    assert_eq!(
        predictor.confirmed_state().map(|(tick, _)| tick),
        Some(prediction_tick)
    );

    let replay_prediction =
        ScopedAuthenticatedPredictionReply::read_frame(&mut raw_prediction.as_slice(), MAX_BYTES)?;
    let error = predictor
        .accept_scoped_prediction(replay_prediction, &registry, 512)
        .unwrap_err();
    assert!(error.to_string().contains("replay"), "{error}");

    for (offset, label) in [
        (SCOPED_SESSION_OFFSET, "session"),
        (SCOPED_EPOCH_OFFSET, "epoch"),
        (SCOPED_PREDICTION_TAG_OFFSET, "tag"),
    ] {
        let mut tampered = raw_prediction.clone();
        tampered[offset] ^= 0x40;
        let frame =
            ScopedAuthenticatedPredictionReply::read_frame(&mut tampered.as_slice(), MAX_BYTES)?;
        let error = predictor
            .accept_scoped_prediction(frame, &registry, 512)
            .unwrap_err();
        assert!(
            error.to_string().contains("authentication"),
            "{label} prediction tamper must fail authentication: {error}"
        );
        assert_eq!(predictor.last_nonce(), Some(prediction_nonce));
        assert_eq!(predictor.epoch(), 21);
        assert_eq!(
            predictor.confirmed_state().map(|(tick, _)| tick),
            Some(prediction_tick)
        );
    }

    // Legacy v1 keyed snapshot clients still work on the same server.
    let mut legacy = ReplicationClient::new();
    let mut stream = connect(address)?;
    legacy.request().write_request(&mut stream)?;
    stream.flush()?;
    let legacy_reply = AuthenticatedReply::read_frame(&mut stream, MAX_BYTES)?;
    legacy.accept_authenticated(legacy_reply, &key)?;
    assert!(legacy.confirmed().is_some());

    // Scoped unsequenced input ack is a scoped keyed record with empty payload.
    let mut stream = connect(address)?;
    stream.write_all(&SCOPED_UNSEQUENCED_INPUT_REQUEST_HEADER)?;
    ScopedCommandRequest {
        session_id: client.session_id(),
        epoch: 21,
    }
    .write(&mut stream)?;
    stream.write_all(&[1])?;
    stream.flush()?;
    let (server_epoch, record) = read_scoped_record(
        &mut stream,
        AuthenticatedRecordKind::ScopedUnsequencedInputAck,
        client.session_id(),
        &key,
        MAX_BYTES,
    )?;
    assert_eq!(server_epoch, 21);
    assert_eq!(record.prefix.len(), 16);
    assert_eq!(&record.prefix[..8], &client.session_id().to_be_bytes());
    assert_eq!(&record.prefix[8..], &21u64.to_be_bytes());
    assert!(record.payload.is_empty());
    let mut unsequenced_watermark = NonceWatermark::new();
    unsequenced_watermark.accept_record(
        &key,
        AuthenticatedRecordKind::ScopedUnsequencedInputAck,
        &record,
    )?;
    assert!(
        unsequenced_watermark
            .accept_record(
                &key,
                AuthenticatedRecordKind::ScopedUnsequencedInputAck,
                &record,
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn scoped_keyed_default_epoch_advances_across_restart() -> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("scoped-epoch-default")?;
    let package = prepare_package(root.path())?;
    let key_path = root.path().join("auth.key");
    std::fs::write(&key_path, format!("{}\n", "5a".repeat(32)))?;
    let key_path_text = key_path.to_str().ok_or("non-UTF-8 key path")?;
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let args = ["--local-input", "--auth-key", key_path_text];

    let (server, address) = start_server(&package, &args)?;
    let mut client = ReplicationClient::new();
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    let first = ScopedAuthenticatedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    let first_epoch = first.epoch;
    assert_ne!(first_epoch, 0);
    client.accept_authenticated_scoped(first, &key)?;
    drop(server);

    let (_server, address) = start_server(&package, &args)?;
    let mut client = ReplicationClient::new();
    let mut stream = connect(address)?;
    write_scoped_snapshot_request(&mut stream, &client.request_scoped())?;
    let second = ScopedAuthenticatedSnapshotReply::read_frame(&mut stream, MAX_BYTES)?;
    assert!(
        second.epoch > first_epoch,
        "default keyed epoch {} did not advance past {first_epoch}",
        second.epoch
    );
    client.accept_authenticated_scoped(second, &key)?;
    Ok(())
}

#[test]
fn scoped_tls_remote_watch_epoch_persistence_resync_and_old_epoch_rejection()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("scoped-tls-epoch")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, Some(&key_hex))?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, Some(&key_hex))?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let epoch_path = client_dir.join("auth.epoch");
    let watermark_path = client_dir.join("auth.watermark");
    assert!(!epoch_path.exists());
    assert!(!watermark_path.exists());

    let (server, address) = start_server(&package, &["--tls", server_dir_text, "--epoch", "41"])?;
    // `VOXY SERVER READY` is printed before the first simulation tick, so an
    // immediate watch on a loaded runner can observe tick 0. Warm the server
    // past tick 0 with a throwaway client so `client_dir` still persists epoch
    // and first watermark from the watched snapshot below.
    let warmup_dir = root.path().join("epoch41-warmup");
    write_client_identity(&warmup_dir, Some(&key_hex))?;
    wait_for_tick_above(&warmup_dir, address, 0)?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(status.success(), "scoped epoch-41 watch failed: {stderr}");
    let first: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(first["kind"], "full");
    assert!(first["tick"].as_u64().ok_or("missing tick")? > 0);
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 41);
    let first_watermark =
        watermark_last(&watermark_path, &key)?.ok_or("missing first watch watermark")?;
    drop(server);

    // Restart with a new epoch and lower ticks: full resync under epoch 42 is
    // accepted and persisted.
    let (_server, address) = start_server(&package, &["--tls", server_dir_text, "--epoch", "42"])?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(status.success(), "scoped epoch-42 watch failed: {stderr}");
    let second: serde_json::Value = serde_json::from_str(stdout.trim())?;
    let second_tick = second["tick"].as_u64().ok_or("missing second tick")?;
    assert_eq!(second["kind"], "full");
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 42);
    let second_watermark =
        watermark_last(&watermark_path, &key)?.ok_or("missing second watch watermark")?;
    assert!(second_watermark > first_watermark);
    let epoch42_bytes = std::fs::read(&epoch_path)?;
    let watermark42_bytes = std::fs::read(&watermark_path)?;

    // An older epoch server (40) whose tick is already higher than the
    // epoch-42 tick must still be rejected: the client resumes with its
    // persisted epoch 42 and never accepts an old-epoch higher-tick frame.
    let (_older_server, older_address) =
        start_server(&package, &["--tls", server_dir_text, "--epoch", "40"])?;
    let probe_dir = root.path().join("older-probe");
    write_client_identity(&probe_dir, Some(&key_hex))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let older_tick = loop {
        let (status, stdout, stderr) = remote(&probe_dir, older_address, &["watch", "1", "0"])?;
        assert!(status.success(), "older-epoch probe watch failed: {stderr}");
        let value: serde_json::Value = serde_json::from_str(stdout.trim())?;
        let tick = value["tick"].as_u64().ok_or("missing older probe tick")?;
        if tick > second_tick {
            break tick;
        }
        assert!(
            Instant::now() < deadline,
            "older epoch server tick {tick} never exceeded {second_tick}"
        );
        thread::sleep(Duration::from_millis(20));
    };
    assert!(older_tick > second_tick);
    let (status, stdout, stderr) = remote(&client_dir, older_address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "older-epoch higher-tick watch unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty(), "stale epoch watch printed state");
    assert!(!stderr.is_empty(), "missing stale epoch diagnostic");
    assert_eq!(std::fs::read(&epoch_path)?, epoch42_bytes);
    assert_eq!(std::fs::read(&watermark_path)?, watermark42_bytes);

    // A fresh client directory/new session is accepted by the current epoch-42
    // server and persists epoch 42.
    let fresh_dir = root.path().join("fresh-client");
    write_client_identity(&fresh_dir, Some(&key_hex))?;
    let (status, stdout, stderr) = remote(&fresh_dir, address, &["watch", "1", "0"])?;
    assert!(status.success(), "fresh-session watch failed: {stderr}");
    let fresh: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(fresh["kind"], "full");
    assert_eq!(read_client_epoch(&fresh_dir.join("auth.epoch"), &key)?, 42);
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one TLS scenario covers session-bound watch/save/send/applied and wrong/unbound-session rejection"
)]
fn scoped_tls_session_binding_and_client_session_env() -> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("scoped-tls-session")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, Some(&key_hex))?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, Some(&key_hex))?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let (_server, address) = start_server(
        &package,
        &[
            "--tls",
            server_dir_text,
            "--epoch",
            "51",
            "--session",
            "4242",
        ],
    )?;

    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "4242")],
    )?;
    assert!(status.success(), "session-bound watch failed: {stderr}");
    let first: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(first["kind"], "full");
    let epoch_path = client_dir.join("auth.epoch");
    let watermark_path = client_dir.join("auth.watermark");
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 51);
    // Matching explicit-session scoped save/send/applied succeed and advance
    // the persisted watermark.
    let session_slot = root.path().join("session-bound.slot");
    let (status, _stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["save", session_slot.to_str().unwrap()],
        &[("VOXY_CLIENT_SESSION", "4242")],
    )?;
    assert!(status.success(), "session-bound save failed: {stderr}");
    assert!(session_slot.exists());
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["send", "1", "right"],
        &[("VOXY_CLIENT_SESSION", "4242")],
    )?;
    assert!(status.success(), "session-bound send failed: {stderr}");
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 1);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote_with_env(
            &client_dir,
            address,
            &["applied"],
            &[("VOXY_CLIENT_SESSION", "4242")],
        )?;
        assert!(status.success(), "session-bound applied failed: {stderr}");
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 1 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "server did not apply session input"
        );
        thread::sleep(Duration::from_millis(20));
    }
    let epoch_bytes = std::fs::read(&epoch_path)?;
    let watermark_bytes = std::fs::read(&watermark_path)?;
    let first_watermark =
        watermark_last(&watermark_path, &key)?.ok_or("missing session watermark")?;

    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "7")],
    )?;
    assert!(
        !status.success(),
        "wrong-session watch unexpectedly succeeded: {stdout}"
    );
    assert!(
        stdout.trim().is_empty(),
        "wrong-session watch printed state"
    );
    assert!(!stderr.is_empty(), "missing wrong-session diagnostic");
    assert_eq!(std::fs::read(&epoch_path)?, epoch_bytes);
    assert_eq!(std::fs::read(&watermark_path)?, watermark_bytes);
    let wrong_slot = root.path().join("wrong-session.slot");
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["save", wrong_slot.to_str().unwrap()],
        &[("VOXY_CLIENT_SESSION", "7")],
    )?;
    assert!(
        !status.success(),
        "wrong-session save unexpectedly succeeded: {stdout}"
    );
    assert!(!wrong_slot.exists(), "wrong-session save wrote a slot");
    assert!(!stderr.is_empty());
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["send", "2", "right"],
        &[("VOXY_CLIENT_SESSION", "7")],
    )?;
    assert!(
        !status.success(),
        "wrong-session send unexpectedly succeeded: {stdout}"
    );
    assert!(!stderr.is_empty());
    assert_eq!(std::fs::read(&epoch_path)?, epoch_bytes);
    assert_eq!(std::fs::read(&watermark_path)?, watermark_bytes);

    // A fresh implicit session is also rejected when the server requires a
    // bound session id.
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "unbound-session watch unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(!stderr.is_empty());
    assert_eq!(std::fs::read(&epoch_path)?, epoch_bytes);
    assert_eq!(std::fs::read(&watermark_path)?, watermark_bytes);

    // The matching explicit token reconnects successfully on a new connection.
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "4242")],
    )?;
    assert!(
        status.success(),
        "reconnected session-bound watch failed: {stderr}"
    );
    let second: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(second["tick"].as_u64().is_some());
    let reconnected_watermark =
        watermark_last(&watermark_path, &key)?.ok_or("missing reconnected watermark")?;
    assert!(reconnected_watermark > first_watermark);
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one test covers scoped character unkeyed/keyed round-trip, scope/epoch/tamper/replay rejection and legacy compatibility"
)]
fn scoped_character_snapshot_epoch_session_tamper_replay_and_legacy()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("scoped-character")?;
    let package = prepare_package(root.path())?;

    // Unkeyed scoped character with server session binding.
    let (_server, address) = start_server(
        &package,
        &["--local-input", "--epoch", "71", "--session", "555"],
    )?;
    let session_id = 555;
    let (server_epoch, sequence, applied_tick, character) =
        CharacterReplicationSnapshot::request_scoped(
            &mut connect(address)?,
            session_id,
            0,
            MAX_BYTES,
        )?;
    assert_eq!(server_epoch, 71);
    assert_eq!(sequence == 0, applied_tick == 0);
    assert!(applied_tick <= character.scene.tick);
    // Wrong session / future epoch scoped requests are rejected by the server.
    assert!(
        CharacterReplicationSnapshot::request_scoped(
            &mut connect(address)?,
            session_id + 1,
            0,
            MAX_BYTES,
        )
        .is_err()
    );
    assert!(
        CharacterReplicationSnapshot::request_scoped(
            &mut connect(address)?,
            session_id,
            72,
            MAX_BYTES,
        )
        .is_err()
    );

    // Old-epoch higher-tick and wrong-session frames are rejected client-side.
    let mut stale_character = character.clone();
    stale_character.scene = TickSnapshot::from_document(100, character.scene.document.clone())?;
    let mut stale_frame = Vec::new();
    stale_character.write_scoped_frame(
        &mut stale_frame,
        session_id,
        70,
        sequence,
        applied_tick,
        MAX_BYTES,
    )?;
    let error = CharacterReplicationSnapshot::accept_scoped_reply(
        &mut stale_frame.as_slice(),
        session_id,
        71,
        MAX_BYTES,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("stale server epoch"),
        "unexpected stale epoch error: {error}"
    );
    let mut wrong_session_frame = Vec::new();
    character.write_scoped_frame(
        &mut wrong_session_frame,
        session_id + 1,
        71,
        sequence,
        applied_tick,
        MAX_BYTES,
    )?;
    let error = CharacterReplicationSnapshot::accept_scoped_reply(
        &mut wrong_session_frame.as_slice(),
        session_id,
        0,
        MAX_BYTES,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("session mismatch"),
        "unexpected session error: {error}"
    );

    // Legacy unkeyed character requests remain accepted on the scoped server and
    // describe the same state. The server keeps ticking between connections, so
    // compare replies only when scoped requests on both sides saw the same tick.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut before = (sequence, applied_tick, character.clone());
    loop {
        let (legacy_sequence, legacy_tick, legacy_character) =
            CharacterReplicationSnapshot::request(&mut connect(address)?, MAX_BYTES)?;
        let (_, sequence, applied_tick, after) = CharacterReplicationSnapshot::request_scoped(
            &mut connect(address)?,
            session_id,
            0,
            MAX_BYTES,
        )?;
        assert!(before.2.scene.tick <= legacy_character.scene.tick);
        assert!(legacy_character.scene.tick <= after.scene.tick);
        if before.2.scene.tick == after.scene.tick {
            assert_eq!(legacy_sequence, before.0);
            assert_eq!(legacy_tick, before.1);
            assert_eq!(legacy_character.scene.tick, before.2.scene.tick);
            break;
        }
        assert!(
            Instant::now() < deadline,
            "no two scoped requests saw the same server tick"
        );
        before = (sequence, applied_tick, after);
    }

    // Durable client epoch helper for scoped character callers: persist the
    // returned server epoch with an anchored companion and reject stale epochs.
    let character_epoch_dir = root.path().join("character-client");
    std::fs::create_dir_all(&character_epoch_dir)?;
    let character_epoch_path = character_epoch_dir.join("auth.epoch");
    assert_eq!(
        persist_client_epoch(&character_epoch_path, None, server_epoch)?,
        server_epoch
    );
    assert_eq!(
        PersistentClientEpoch::load(&character_epoch_path, None)?.epoch(),
        server_epoch
    );
    assert!(state_anchor_path(&character_epoch_path).exists());
    let mut character_epoch = PersistentClientEpoch::load(&character_epoch_path, None)?;
    assert!(character_epoch.accept(server_epoch - 1).is_err());

    // Keyed scoped character with session binding.
    let key_path = root.path().join("character-auth.key");
    std::fs::write(&key_path, format!("{}\n", "5a".repeat(32)))?;
    let key_path_text = key_path.to_str().ok_or("non-UTF-8 key path")?;
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let wrong_key = ReplicationKey::from_bytes([0x5b; 32]);
    let (_keyed_server, keyed_address) = start_server(
        &package,
        &[
            "--local-input",
            "--auth-key",
            key_path_text,
            "--epoch",
            "72",
            "--session",
            "555",
        ],
    )?;
    let mut watermark = NonceWatermark::new();
    let mut recording = RecordingStream {
        inner: connect(keyed_address)?,
        read: Vec::new(),
    };
    let (server_epoch, sequence, applied_tick, keyed_character) =
        CharacterReplicationSnapshot::request_scoped_authenticated(
            &mut recording,
            555,
            0,
            &key,
            &mut watermark,
            MAX_BYTES,
        )?;
    let raw_frame = std::mem::take(&mut recording.read);
    drop(recording);
    assert_eq!(server_epoch, 72);
    assert_eq!(
        keyed_character.scene.document.objects.len(),
        character.scene.document.objects.len()
    );
    let nonce = watermark.last().ok_or("missing character nonce")?;
    assert!(raw_frame.starts_with(&SCOPED_AUTHENTICATED_CHARACTER_HEADER));

    // Replay of the accepted signed frame is rejected without watermark movement.
    let error = CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
        &mut raw_frame.as_slice(),
        555,
        0,
        &key,
        &mut watermark,
        MAX_BYTES,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("replay"),
        "unexpected replay error: {error}"
    );
    assert_eq!(watermark.last(), Some(nonce));

    // Header/session/epoch/family/nonce/tag/payload tampering is rejected.
    let tag_offset = 5 + 32 + 8;
    let payload_offset =
        authenticated_record_overhead(AuthenticatedRecordKind::ScopedCharacter.prefix_len());
    for (offset, label) in [
        (0, "header"),
        (5, "session"),
        (13, "epoch"),
        (21, "applied sequence"),
        (29, "applied tick"),
        (5 + 32, "nonce"),
        (tag_offset, "tag"),
        (payload_offset, "payload"),
    ] {
        let mut tampered = raw_frame.clone();
        tampered[offset] ^= 0x40;
        let mut fresh = NonceWatermark::new();
        let result = CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
            &mut tampered.as_slice(),
            555,
            0,
            &key,
            &mut fresh,
            MAX_BYTES,
        );
        assert!(result.is_err(), "{label} tamper accepted");
        assert_eq!(fresh.last(), None, "{label} tamper advanced watermark");
    }

    // Wrong key and validly signed wrong-session frames are rejected.
    let mut fresh = NonceWatermark::new();
    assert!(
        CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
            &mut raw_frame.as_slice(),
            555,
            0,
            &wrong_key,
            &mut fresh,
            MAX_BYTES,
        )
        .is_err()
    );
    assert_eq!(fresh.last(), None);
    let mut wrong_session = Vec::new();
    keyed_character.write_scoped_authenticated_frame(
        &mut wrong_session,
        999,
        72,
        sequence,
        applied_tick,
        200,
        &key,
        MAX_BYTES,
    )?;
    let mut fresh = NonceWatermark::new();
    let error = CharacterReplicationSnapshot::accept_scoped_authenticated_reply(
        &mut wrong_session.as_slice(),
        555,
        0,
        &key,
        &mut fresh,
        MAX_BYTES,
    )
    .unwrap_err();
    assert!(
        error.to_string().contains("session mismatch"),
        "unexpected signed session error: {error}"
    );
    assert_eq!(fresh.last(), None);

    // Legacy keyed character requests remain accepted and verified.
    let mut legacy_watermark = NonceWatermark::new();
    let (_sequence, _tick, legacy_character) = CharacterReplicationSnapshot::request_authenticated(
        &mut connect(keyed_address)?,
        &key,
        &mut legacy_watermark,
        MAX_BYTES,
    )?;
    assert!(legacy_character.scene.tick >= keyed_character.scene.tick);
    assert!(legacy_watermark.last().is_some());
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one TLS scenario covers scoped checkpoint/send/applied persistence, epoch change resync, stale-old-epoch rejection and legacy fallback"
)]
fn scoped_tls_commands_epoch_change_stale_old_epoch_and_legacy_fallback()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("scoped-tls-commands")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, Some(&key_hex))?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, Some(&key_hex))?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let epoch_path = client_dir.join("auth.epoch");
    let watermark_path = client_dir.join("auth.watermark");
    assert!(!epoch_path.exists());
    assert!(!watermark_path.exists());

    let (server, address) = start_server(&package, &["--tls", server_dir_text, "--epoch", "61"])?;
    let slot1 = root.path().join("scoped-1.slot");
    let (status, stdout, stderr) =
        remote(&client_dir, address, &["save", slot1.to_str().unwrap()])?;
    assert!(status.success(), "scoped save failed: {stderr}");
    let saved: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(saved["tick"].as_u64().is_some());
    assert!(slot1.exists());
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 61);
    let watermark_after_save =
        watermark_last(&watermark_path, &key)?.ok_or("missing save watermark")?;

    let (status, stdout, stderr) = remote(&client_dir, address, &["send", "1", "right"])?;
    assert!(status.success(), "scoped send failed: {stderr}");
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 1);
    let after_send = watermark_last(&watermark_path, &key)?.ok_or("missing send watermark")?;
    assert!(after_send > watermark_after_save);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote(&client_dir, address, &["applied"])?;
        assert!(status.success(), "scoped applied failed: {stderr}");
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 1 {
            assert!(applied["applied"].as_u64().ok_or("missing applied tick")? > 0);
            break;
        }
        assert!(Instant::now() < deadline, "server did not apply input 1");
        thread::sleep(Duration::from_millis(20));
    }
    let after_applied =
        watermark_last(&watermark_path, &key)?.ok_or("missing applied watermark")?;
    assert!(after_applied > after_send);
    drop(server);

    // Restart with a new epoch: the next save/send/applied carry the persisted
    // epoch 61, accept epoch 62, and persist it.
    let (_server, address) = start_server(&package, &["--tls", server_dir_text, "--epoch", "62"])?;
    let slot2 = root.path().join("scoped-2.slot");
    let (status, stdout, stderr) =
        remote(&client_dir, address, &["save", slot2.to_str().unwrap()])?;
    assert!(status.success(), "epoch-62 scoped save failed: {stderr}");
    let saved: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(saved["tick"].as_u64().is_some());
    assert!(slot2.exists());
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 62);
    let epoch62_bytes = std::fs::read(&epoch_path)?;

    let (status, stdout, stderr) = remote(&client_dir, address, &["send", "1", "left"])?;
    assert!(status.success(), "epoch-62 scoped send failed: {stderr}");
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 1);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote(&client_dir, address, &["applied"])?;
        assert!(status.success(), "epoch-62 applied failed: {stderr}");
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 1 {
            break;
        }
        assert!(Instant::now() < deadline, "server did not apply input 1");
        thread::sleep(Duration::from_millis(20));
    }
    let watermark_after_commands = std::fs::read(&watermark_path)?;

    // An older epoch server (60) is rejected even though its checkpoint is a
    // complete authoritative state: the request carries persisted epoch 62.
    let (_old_server, old_address) =
        start_server(&package, &["--tls", server_dir_text, "--epoch", "60"])?;
    let old_slot = root.path().join("old-epoch.slot");
    let (status, stdout, stderr) = remote(
        &client_dir,
        old_address,
        &["save", old_slot.to_str().unwrap()],
    )?;
    assert!(
        !status.success(),
        "old-epoch scoped save unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(!stderr.is_empty());
    assert!(!old_slot.exists(), "old-epoch save wrote a slot file");
    assert_eq!(std::fs::read(&epoch_path)?, epoch62_bytes);
    assert_eq!(std::fs::read(&watermark_path)?, watermark_after_commands);

    // VOXY_CLIENT_LEGACY=1 keeps watch/send/applied/save working on legacy v1
    // requests against the current server without changing scoped state.
    let legacy_slot = root.path().join("legacy.slot");
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["save", legacy_slot.to_str().unwrap()],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(status.success(), "legacy-mode save failed: {stderr}");
    let saved: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(saved["tick"].as_u64().is_some());
    assert!(legacy_slot.exists());
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["send", "2", "right"],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(status.success(), "legacy-mode send failed: {stderr}");
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 2);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote_with_env(
            &client_dir,
            address,
            &["applied"],
            &[("VOXY_CLIENT_LEGACY", "1")],
        )?;
        assert!(status.success(), "legacy-mode applied failed: {stderr}");
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 2 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "server did not apply legacy input"
        );
        thread::sleep(Duration::from_millis(20));
    }
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(status.success(), "legacy-mode watch failed: {stderr}");
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 62);
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one TLS scenario covers corrupt and foreign-tagged auth.epoch with legacy fallback and scoped fail-closed paths"
)]
fn legacy_fallback_ignores_corrupt_or_foreign_epoch_while_scoped_fails_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("legacy-epoch")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let other_key = ReplicationKey::from_bytes([0x5b; 32]);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, Some(&key_hex))?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, Some(&key_hex))?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let (_server, address) = start_server(&package, &["--tls", server_dir_text, "--epoch", "71"])?;
    let epoch_path = client_dir.join("auth.epoch");
    let watermark_path = client_dir.join("auth.watermark");

    // Corrupt auth.epoch: all legacy fallback commands still work and leave the
    // corrupt epoch file untouched.
    std::fs::write(&epoch_path, b"corrupt client epoch")?;
    let corrupt_epoch = std::fs::read(&epoch_path)?;
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(
        status.success(),
        "legacy watch with corrupt epoch failed: {stderr}"
    );
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    assert_eq!(std::fs::read(&epoch_path)?, corrupt_epoch);

    let corrupt_slot = root.path().join("legacy-corrupt.slot");
    let (status, _stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["save", corrupt_slot.to_str().unwrap()],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(
        status.success(),
        "legacy save with corrupt epoch failed: {stderr}"
    );
    assert!(corrupt_slot.exists());
    assert_eq!(std::fs::read(&epoch_path)?, corrupt_epoch);

    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["send", "1", "right"],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(
        status.success(),
        "legacy send with corrupt epoch failed: {stderr}"
    );
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 1);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote_with_env(
            &client_dir,
            address,
            &["applied"],
            &[("VOXY_CLIENT_LEGACY", "1")],
        )?;
        assert!(
            status.success(),
            "legacy applied with corrupt epoch failed: {stderr}"
        );
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 1 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "server did not apply legacy input"
        );
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(std::fs::read(&epoch_path)?, corrupt_epoch);
    let watermark_after_corrupt_legacy = std::fs::read(&watermark_path)?;

    // Scoped paths still fail closed when auth.epoch is corrupt.
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "scoped watch with corrupt epoch unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(
        stderr.contains("epoch"),
        "unexpected scoped corrupt-epoch error: {stderr}"
    );
    let scoped_corrupt_slot = root.path().join("scoped-corrupt.slot");
    let (status, stdout, stderr) = remote(
        &client_dir,
        address,
        &["save", scoped_corrupt_slot.to_str().unwrap()],
    )?;
    assert!(
        !status.success(),
        "scoped save with corrupt epoch unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(stderr.contains("epoch"), "{stderr}");
    assert!(!scoped_corrupt_slot.exists());
    assert_eq!(std::fs::read(&epoch_path)?, corrupt_epoch);
    assert_eq!(
        std::fs::read(&watermark_path)?,
        watermark_after_corrupt_legacy
    );

    // Foreign-key-tagged anchored auth.epoch (valid primary+anchor pair under
    // another key): the foreign anchor tag is rejected, legacy fallback
    // commands still work, and scoped paths fail closed.
    write_keyed_client_epoch(&epoch_path, 99, &other_key)?;
    let foreign_error = PersistentClientEpoch::load(&epoch_path, Some(&key))
        .expect_err("foreign-key epoch tag must be rejected")
        .to_string();
    assert!(
        foreign_error.contains("authentication") || foreign_error.contains("anchor"),
        "unexpected foreign-key epoch error: {foreign_error}"
    );
    let foreign_epoch = std::fs::read(&epoch_path)?;
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(
        status.success(),
        "legacy watch with foreign epoch failed: {stderr}"
    );
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    assert_eq!(std::fs::read(&epoch_path)?, foreign_epoch);
    let foreign_slot = root.path().join("legacy-foreign.slot");
    let (status, _stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["save", foreign_slot.to_str().unwrap()],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(
        status.success(),
        "legacy save with foreign epoch failed: {stderr}"
    );
    assert!(foreign_slot.exists());
    assert_eq!(std::fs::read(&epoch_path)?, foreign_epoch);
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["send", "2", "left"],
        &[("VOXY_CLIENT_LEGACY", "1")],
    )?;
    assert!(
        status.success(),
        "legacy send with foreign epoch failed: {stderr}"
    );
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 2);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote_with_env(
            &client_dir,
            address,
            &["applied"],
            &[("VOXY_CLIENT_LEGACY", "1")],
        )?;
        assert!(
            status.success(),
            "legacy applied with foreign epoch failed: {stderr}"
        );
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 2 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "server did not apply legacy input 2"
        );
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(std::fs::read(&epoch_path)?, foreign_epoch);
    let watermark_after_foreign_legacy = std::fs::read(&watermark_path)?;

    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "scoped watch with foreign epoch unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(
        stderr.contains("epoch") || stderr.contains("authentication"),
        "unexpected scoped foreign-epoch error: {stderr}"
    );
    let scoped_foreign_slot = root.path().join("scoped-foreign.slot");
    let (status, stdout, stderr) = remote(
        &client_dir,
        address,
        &["save", scoped_foreign_slot.to_str().unwrap()],
    )?;
    assert!(
        !status.success(),
        "scoped save with foreign epoch unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(
        stderr.contains("epoch") || stderr.contains("authentication"),
        "{stderr}"
    );
    assert!(!scoped_foreign_slot.exists());
    assert_eq!(std::fs::read(&epoch_path)?, foreign_epoch);
    assert_eq!(
        std::fs::read(&watermark_path)?,
        watermark_after_foreign_legacy
    );
    Ok(())
}

#[test]
fn legacy_v1_is_rejected_by_default_and_requires_explicit_opt_in()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("legacy-default-deny")?;
    let package = prepare_package(root.path())?;
    let (_server, address) = start_server_strict(&package, &[])?;
    let client = ReplicationClient::new();
    let mut stream = connect(address)?;
    client.request().write_request(&mut stream)?;
    stream.flush()?;
    let error = SnapshotUpdate::read_frame(&mut stream, MAX_BYTES).unwrap_err();
    assert!(
        matches!(error, SceneDeltaStreamError::Io(_)),
        "legacy v1 request must be denied by default, got: {error}"
    );
    assert!(client.confirmed().is_none());

    // Explicit opt-in restores legacy v1 compatibility.
    let (_legacy_server, legacy_address) = start_server_strict(&package, &["--allow-legacy-v1"])?;
    let mut legacy = ReplicationClient::new();
    let mut stream = connect(legacy_address)?;
    legacy.request().write_request(&mut stream)?;
    stream.flush()?;
    let reply = SnapshotUpdate::read_frame(&mut stream, MAX_BYTES)?;
    assert!(matches!(&reply, SnapshotUpdate::Full(_)));
    legacy.accept(reply)?;
    assert!(legacy.confirmed().is_some());

    // The environment switch enables the same explicit opt-in.
    let (_env_server, env_address) =
        start_server_strict_env(&package, &[], &[("VOXY_SERVER_ALLOW_LEGACY_V1", "1")])?;
    let mut env_client = ReplicationClient::new();
    let mut stream = connect(env_address)?;
    env_client.request().write_request(&mut stream)?;
    stream.flush()?;
    let reply = SnapshotUpdate::read_frame(&mut stream, MAX_BYTES)?;
    env_client.accept(reply)?;
    assert!(env_client.confirmed().is_some());
    Ok(())
}

#[test]
fn unkeyed_tls_epoch_persists_across_restart_and_anchors_fail_closed()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("unkeyed-epoch")?;
    let package = prepare_package(root.path())?;
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, None)?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, None)?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let server_epoch_path = server_dir.join("auth.epoch");
    let server_epoch_anchor = state_anchor_path(&server_epoch_path);
    let client_epoch_path = client_dir.join("auth.epoch");
    let failure_args = ["127.0.0.1:0", "--tls", server_dir_text, "--allow-legacy-v1"];

    let (server, address) = start_server(&package, &["--tls", server_dir_text])?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(status.success(), "first unkeyed TLS watch failed: {stderr}");
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    let first_epoch = PersistentClientEpoch::load(&server_epoch_path, None)?.epoch();
    assert!(first_epoch > 0);
    assert_eq!(
        PersistentClientEpoch::load(&client_epoch_path, None)?.epoch(),
        first_epoch
    );
    let first_primary = std::fs::read(&server_epoch_path)?;
    drop(server);

    let (server, address) = start_server(&package, &["--tls", server_dir_text])?;
    let second_epoch = PersistentClientEpoch::load(&server_epoch_path, None)?.epoch();
    assert!(
        second_epoch > first_epoch,
        "unkeyed TLS restart must advance the persisted epoch: {first_epoch} -> {second_epoch}"
    );
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        status.success(),
        "second unkeyed TLS watch failed: {stderr}"
    );
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    assert_eq!(
        PersistentClientEpoch::load(&client_epoch_path, None)?.epoch(),
        second_epoch
    );
    let second_primary = std::fs::read(&server_epoch_path)?;
    let second_anchor = std::fs::read(&server_epoch_anchor)?;
    drop(server);

    // Rolling back the server epoch files fails startup before READY.
    std::fs::write(&server_epoch_path, &first_primary)?;
    let (status, output) = failing_startup(&package, &failure_args)?;
    assert!(!status.success());
    assert!(!output.contains(READY_PREFIX));
    assert!(
        output.contains("epoch"),
        "unexpected rollback error: {output}"
    );
    std::fs::write(&server_epoch_path, &second_primary)?;

    // Corrupting the primary or deleting only its anchor fails closed.
    std::fs::write(&server_epoch_path, b"corrupt server epoch")?;
    let (status, output) = failing_startup(&package, &failure_args)?;
    assert!(!status.success());
    assert!(!output.contains(READY_PREFIX));
    assert!(
        output.contains("epoch"),
        "unexpected corrupt error: {output}"
    );
    std::fs::write(&server_epoch_path, &second_primary)?;
    std::fs::remove_file(&server_epoch_anchor)?;
    let (status, output) = failing_startup(&package, &failure_args)?;
    assert!(!status.success());
    assert!(!output.contains(READY_PREFIX));
    assert!(
        output.contains("anchor") || output.contains("epoch"),
        "unexpected missing-anchor error: {output}"
    );
    std::fs::write(&server_epoch_anchor, &second_anchor)?;

    // Deleting the whole trusted pair is the documented inherent reset limit:
    // a fresh server starts with a new wall-clock epoch above the old one.
    std::fs::remove_file(&server_epoch_path)?;
    std::fs::remove_file(&server_epoch_anchor)?;
    let (server, address) = start_server(&package, &["--tls", server_dir_text])?;
    let fresh_epoch = PersistentClientEpoch::load(&server_epoch_path, None)?.epoch();
    assert!(fresh_epoch > second_epoch);
    let (status, _stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        status.success(),
        "fresh-pair unkeyed watch failed: {stderr}"
    );
    drop(server);
    Ok(())
}

#[test]
fn tls_default_identity_session_binding_and_opt_out() -> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("tls-identity-session")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, Some(&key_hex))?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, Some(&key_hex))?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let epoch_path = client_dir.join("auth.epoch");
    let watermark_path = client_dir.join("auth.watermark");

    // Keyed TLS defaults to binding scoped sessions to the client certificate
    // identity; the matching certificate-derived session is accepted.
    let (server, address) = start_server(&package, &["--tls", server_dir_text, "--epoch", "41"])?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        status.success(),
        "identity-bound default watch failed: {stderr}"
    );
    assert!(stdout.trim().len() > 1);
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 41);
    let epoch_bytes = std::fs::read(&epoch_path)?;
    let watermark_bytes = std::fs::read(&watermark_path)?;

    // An explicit mismatched session token is rejected before state changes.
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "7")],
    )?;
    assert!(
        !status.success(),
        "mismatched session token unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(!stderr.is_empty());
    assert_eq!(std::fs::read(&epoch_path)?, epoch_bytes);
    assert_eq!(std::fs::read(&watermark_path)?, watermark_bytes);
    drop(server);

    // Explicit opt-out allows clients to choose arbitrary non-zero sessions.
    let (server, address) = start_server(
        &package,
        &[
            "--tls",
            server_dir_text,
            "--no-session-binding",
            "--epoch",
            "42",
        ],
    )?;
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "7")],
    )?;
    assert!(
        status.success(),
        "session-binding opt-out watch failed: {stderr}"
    );
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 42);
    drop(server);

    // The environment variable provides the same opt-out.
    let (server, address) = start_server_env(
        &package,
        &["--tls", server_dir_text, "--epoch", "43"],
        &[("VOXY_SERVER_NO_SESSION_BINDING", "1")],
    )?;
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "8")],
    )?;
    assert!(
        status.success(),
        "session-binding env opt-out watch failed: {stderr}"
    );
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 43);
    drop(server);
    Ok(())
}

#[test]
fn scoped_watch_watermark_failure_prints_nothing_and_keeps_state()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("watch-watermark-fail")?;
    let package = prepare_package(root.path())?;
    let key_hex = "5a".repeat(32);
    let key = ReplicationKey::from_bytes([0x5a; 32]);
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, Some(&key_hex))?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, Some(&key_hex))?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let epoch_path = client_dir.join("auth.epoch");
    let watermark_path = client_dir.join("auth.watermark");

    // Setup watch under epoch 51 persists client epoch 51 and a first watermark.
    let (server, address) = start_server(&package, &["--tls", server_dir_text, "--epoch", "51"])?;
    let (status, _stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(status.success(), "setup watch failed: {stderr}");
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 51);
    drop(server);
    let old_epoch_bytes = std::fs::read(&epoch_path)?;
    let watermark_bytes = std::fs::read(&watermark_path)?;
    let watermark_before = watermark_last(&watermark_path, &key)?;

    // Restart under a higher epoch 52 and hold the watermark sibling lock. The
    // reply arrives and stages; epoch 52 is persisted BEFORE watermark failure,
    // but the watermark, receiver commit and printed output must not advance.
    let (_server, address) = start_server(&package, &["--tls", server_dir_text, "--epoch", "52"])?;
    let mut lock_name = watermark_path.as_os_str().to_os_string();
    lock_name.push(".lock");
    let lock_path = PathBuf::from(lock_name);
    std::fs::create_dir(&lock_path)?;
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        !status.success(),
        "watch with locked watermark unexpectedly succeeded: {stdout}"
    );
    assert!(
        stdout.trim().is_empty(),
        "state printed despite failed persistence"
    );
    assert!(
        stderr.contains("lock") || stderr.contains("watermark"),
        "unexpected watermark failure diagnostic: {stderr}"
    );
    // Meaningful epoch assertion: watch persists the advanced epoch 52 before
    // the later watermark persistence step fails (and before printing/commit).
    assert_eq!(
        read_client_epoch(&epoch_path, &key)?,
        52,
        "watch must persist the advanced epoch before watermark persistence"
    );
    assert_ne!(std::fs::read(&epoch_path)?, old_epoch_bytes);
    assert_eq!(std::fs::read(&watermark_path)?, watermark_bytes);
    assert_eq!(watermark_last(&watermark_path, &key)?, watermark_before);
    std::fs::remove_dir(&lock_path)?;

    // Removing the interference lets the next scoped watch proceed normally.
    let (status, stdout, stderr) = remote(&client_dir, address, &["watch", "1", "0"])?;
    assert!(
        status.success(),
        "watch after lock release failed: {stderr}"
    );
    assert!(stdout.trim().len() > 1);
    assert_eq!(read_client_epoch(&epoch_path, &key)?, 52);
    assert!(watermark_last(&watermark_path, &key)? > watermark_before);
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one loopback identity scenario covers the full command/role matrix, spoofing, hot reload, revocation and audit counters"
)]
fn identity_loopback_policy_matrix_spoof_revocation_and_hot_reload()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("identity-loopback")?;
    let package = prepare_package(root.path())?;
    let keys = [
        ("alice", 0xa1_u8, ReplicationKey::from_bytes([0xa1; 32])),
        ("bob", 0xb2_u8, ReplicationKey::from_bytes([0xb2; 32])),
        ("carol", 0xc3_u8, ReplicationKey::from_bytes([0xc3; 32])),
        ("dave", 0xd4_u8, ReplicationKey::from_bytes([0xd4; 32])),
        ("erin", 0xe5_u8, ReplicationKey::from_bytes([0xe5; 32])),
    ];
    for (name, seed, _) in &keys {
        write_identity_key(&root.path().join(format!("{name}.key")), *seed)?;
    }
    let config_path = root.path().join("identities.json");
    let config = identity_config(
        vec![
            identity_entry("alice", "controller", "alice.key", None),
            identity_entry("bob", "spectator", "bob.key", None),
            identity_entry("carol", "observer", "carol.key", None),
            identity_entry("dave", "operator", "dave.key", None),
            identity_entry("erin", "sender", "erin.key", None),
        ],
        &[],
    );
    write_identity_config(&config_path, &config)?;
    let config_text = config_path.to_str().ok_or("non-UTF-8 identity config")?;
    let (_server, address) = start_server_strict_env(
        &package,
        &["--local-input", "--epoch", "91"],
        &[("VOXY_SERVER_IDENTITIES", config_text)],
    )?;
    let baseline = identity_snapshot_body()?;
    let exchange = |key: &ReplicationKey,
                    command: IdentityCommand,
                    identity: &str,
                    session: u64,
                    epoch: u64,
                    body: &[u8]| {
        identity_exchange(address, key, command, identity, session, epoch, body)
    };
    let all = [
        IdentityCommand::Snapshot,
        IdentityCommand::Save,
        IdentityCommand::SequencedInput,
        IdentityCommand::Applied,
        IdentityCommand::Checkpoint,
        IdentityCommand::Character,
        IdentityCommand::Prediction,
        IdentityCommand::UnsequencedInput,
    ];
    let allowed: &[(&str, &[IdentityCommand])] = &[
        (
            "alice",
            &[
                IdentityCommand::Snapshot,
                IdentityCommand::Save,
                IdentityCommand::SequencedInput,
                IdentityCommand::Applied,
                IdentityCommand::Checkpoint,
                IdentityCommand::Character,
                IdentityCommand::Prediction,
                IdentityCommand::UnsequencedInput,
            ],
        ),
        (
            "bob",
            &[
                IdentityCommand::Snapshot,
                IdentityCommand::Applied,
                IdentityCommand::Character,
                IdentityCommand::Prediction,
            ],
        ),
        ("carol", &[IdentityCommand::Snapshot]),
        (
            "dave",
            &[IdentityCommand::Snapshot, IdentityCommand::Checkpoint],
        ),
        (
            "erin",
            &[
                IdentityCommand::SequencedInput,
                IdentityCommand::UnsequencedInput,
            ],
        ),
    ];
    let mut session = 1000_u64;
    for (name, _, key) in &keys {
        let permitted: &[IdentityCommand] =
            match allowed.iter().find(|(identity, _)| identity == name) {
                Some((_, commands)) => commands,
                None => &[],
            };
        for command in all {
            session += 1;
            let body = match command {
                IdentityCommand::Snapshot | IdentityCommand::Prediction => baseline.clone(),
                IdentityCommand::UnsequencedInput => vec![0],
                IdentityCommand::SequencedInput => {
                    let mut body = [0u8; 9];
                    body[..8].copy_from_slice(&1_u64.to_be_bytes());
                    body[8] = 1;
                    body.to_vec()
                }
                _ => Vec::new(),
            };
            let result = exchange(key, command, name, session, 91, &body);
            if permitted.contains(&command) {
                let reply = result.map_err(|error| {
                    format!("{name} should be allowed {}: {error}", command.name())
                })?;
                assert_eq!(reply.command, command);
                assert_eq!(reply.identity, *name);
                assert!(!reply.role.is_empty());
                match command {
                    IdentityCommand::Snapshot => {
                        let mut cursor = reply.inner.as_slice();
                        let snapshot = ScopedSnapshotReply::read_frame(&mut cursor, MAX_BYTES)?;
                        assert!(cursor.is_empty());
                        assert_eq!(snapshot.session_id, session);
                        assert_eq!(snapshot.epoch, 91);
                    }
                    IdentityCommand::Prediction => {
                        let mut cursor = reply.inner.as_slice();
                        let prediction = ScopedPredictionReply::read_frame(&mut cursor, MAX_BYTES)?;
                        assert!(cursor.is_empty());
                        assert_eq!(prediction.session_id, session);
                        assert_eq!(prediction.epoch, 91);
                    }
                    IdentityCommand::Character => {
                        let (epoch, _, _, character) =
                            CharacterReplicationSnapshot::accept_scoped_reply(
                                &mut reply.inner.as_slice(),
                                session,
                                91,
                                MAX_BYTES,
                            )?;
                        assert_eq!(epoch, 91);
                        assert!(character.scene.tick > 0);
                    }
                    IdentityCommand::Checkpoint | IdentityCommand::Save => {
                        assert_eq!(&reply.inner[..5], b"VXSG\x03");
                        let mut cursor = &reply.inner[5..];
                        let scope = ScopedCommandRequest::read(&mut cursor)?;
                        assert_eq!(scope.session_id, session);
                        assert_eq!(scope.epoch, 91);
                        let tick = u64::from_be_bytes(cursor[..8].try_into()?);
                        let sequence = u64::from_be_bytes(cursor[8..16].try_into()?);
                        let applied = u64::from_be_bytes(cursor[16..24].try_into()?);
                        let size = u32::from_be_bytes(cursor[24..28].try_into()?) as usize;
                        assert_eq!(28 + size, cursor.len());
                        assert!(size > 0);
                        assert!(applied <= tick);
                        assert_eq!(sequence == 0, applied == 0);
                    }
                    IdentityCommand::SequencedInput => {
                        assert_eq!(&reply.inner[..5], b"VXSI\x06");
                        let mut cursor = &reply.inner[5..];
                        let scope = ScopedCommandRequest::read(&mut cursor)?;
                        assert_eq!(scope.session_id, session);
                        assert_eq!(cursor.len(), 8);
                        assert_eq!(u64::from_be_bytes(cursor.try_into()?), 1);
                    }
                    IdentityCommand::UnsequencedInput => {
                        assert_eq!(&reply.inner[..5], b"VXSI\x05");
                        let mut cursor = &reply.inner[5..];
                        let scope = ScopedCommandRequest::read(&mut cursor)?;
                        assert_eq!(scope.session_id, session);
                        assert!(cursor.is_empty());
                    }
                    IdentityCommand::Applied => {
                        assert_eq!(&reply.inner[..5], b"VXSP\x06");
                        let mut cursor = &reply.inner[5..];
                        let scope = ScopedCommandRequest::read(&mut cursor)?;
                        assert_eq!(scope.session_id, session);
                        assert_eq!(cursor.len(), 16);
                    }
                }
            } else {
                let error = result.expect_err(&format!("{name} must be denied {}", command.name()));
                assert!(
                    error.contains("lacks capability")
                        && error.contains(command.capability().name()),
                    "unexpected denial for {name}/{}: {error}",
                    command.name()
                );
            }
        }
    }

    // Unauthorized send attempts above must not have advanced the input
    // sequence. Alice (controller) can continue with sequence 2.
    session += 1;
    let mut body = [0u8; 9];
    body[..8].copy_from_slice(&2_u64.to_be_bytes());
    body[8] = 1;
    let reply = exchange(
        &keys[0].2,
        IdentityCommand::SequencedInput,
        "alice",
        session,
        91,
        &body,
    )?;
    assert_eq!(&reply.inner[..5], b"VXSI\x06");
    let mut cursor = &reply.inner[5..];
    let _scope = ScopedCommandRequest::read(&mut cursor)?;
    assert_eq!(u64::from_be_bytes(cursor.try_into()?), 2);

    // Spoofed identity (wrong key), unknown identity and malformed envelope.
    session += 1;
    let error = exchange(
        &keys[0].2,
        IdentityCommand::Snapshot,
        "bob",
        session,
        91,
        &baseline,
    )
    .unwrap_err();
    assert!(error.contains("request authentication failed"), "{error}");
    let error = exchange(
        &keys[0].2,
        IdentityCommand::Snapshot,
        "mallory",
        session,
        91,
        &baseline,
    )
    .unwrap_err();
    assert!(error.contains("unknown identity"), "{error}");
    let mut malformed = connect(address)?;
    malformed.write_all(&[b'V', b'X', b'I', b'D', 1, 0, 0])?;
    malformed.flush()?;
    let error = IdentityReply::read_frame(&mut malformed, MAX_BYTES).unwrap_err();
    assert!(
        error.to_string().contains("identity protocol rejected"),
        "unexpected malformed error: {error}"
    );

    // Hot reload: downgrade alice controller -> observer. Her existing session
    // is invalidated; unchanged bob's existing session remains valid; new alice
    // sessions get observer capabilities and the advanced server epoch.
    let alice_key = &keys[0].2;
    let bob_key = &keys[1].2;
    let bob_session = 5555_u64;
    assert!(
        exchange(
            bob_key,
            IdentityCommand::Snapshot,
            "bob",
            bob_session,
            91,
            &baseline
        )
        .is_ok()
    );
    let alice_session = 4444_u64;
    assert!(
        exchange(
            alice_key,
            IdentityCommand::Snapshot,
            "alice",
            alice_session,
            91,
            &baseline
        )
        .is_ok()
    );
    let downgraded = identity_config(
        vec![
            identity_entry("alice", "observer", "alice.key", None),
            identity_entry("bob", "spectator", "bob.key", None),
            identity_entry("carol", "observer", "carol.key", None),
            identity_entry("dave", "operator", "dave.key", None),
            identity_entry("erin", "sender", "erin.key", None),
        ],
        &[],
    );
    write_identity_config(&config_path, &downgraded)?;
    let error = exchange(
        alice_key,
        IdentityCommand::Snapshot,
        "alice",
        alice_session,
        91,
        &baseline,
    )
    .unwrap_err();
    assert!(
        error.contains("invalidated") || error.contains("session"),
        "expected invalidated session, got: {error}"
    );
    let reply = exchange(
        alice_key,
        IdentityCommand::Snapshot,
        "alice",
        4445,
        91,
        &baseline,
    )?;
    assert_eq!(reply.role, "observer");
    let mut cursor = reply.inner.as_slice();
    let snapshot = ScopedSnapshotReply::read_frame(&mut cursor, MAX_BYTES)?;
    assert_eq!(snapshot.epoch, 92);
    let error = exchange(alice_key, IdentityCommand::Save, "alice", 4445, 91, &[]).unwrap_err();
    assert!(
        error.contains("lacks capability") && error.contains("save"),
        "{error}"
    );
    assert!(
        exchange(
            bob_key,
            IdentityCommand::Snapshot,
            "bob",
            bob_session,
            91,
            &baseline
        )
        .is_ok(),
        "unchanged bob session must survive another identity's role change"
    );

    // Upgrade alice back to controller: old observer session is invalidated,
    // a fresh session can save again.
    write_identity_config(&config_path, &config)?;
    let error = exchange(
        alice_key,
        IdentityCommand::Snapshot,
        "alice",
        4445,
        92,
        &baseline,
    )
    .unwrap_err();
    assert!(
        error.contains("invalidated") || error.contains("session"),
        "{error}"
    );
    let save_reply = exchange(alice_key, IdentityCommand::Save, "alice", 4446, 92, &[])?;
    assert_eq!(save_reply.role, "controller");
    assert_eq!(&save_reply.inner[..5], b"VXSG\x03");

    // Revoke bob: existing and new bob sessions are rejected; alice's active
    // session continues to work.
    let revoked = identity_config(
        vec![
            identity_entry("alice", "controller", "alice.key", None),
            identity_entry("bob", "spectator", "bob.key", None),
            identity_entry("carol", "observer", "carol.key", None),
            identity_entry("dave", "operator", "dave.key", None),
            identity_entry("erin", "sender", "erin.key", None),
        ],
        &["bob"],
    );
    write_identity_config(&config_path, &revoked)?;
    let error = exchange(
        bob_key,
        IdentityCommand::Snapshot,
        "bob",
        bob_session,
        92,
        &baseline,
    )
    .unwrap_err();
    assert!(error.contains("revoked"), "{error}");
    let error = exchange(
        bob_key,
        IdentityCommand::Snapshot,
        "bob",
        6666,
        92,
        &baseline,
    )
    .unwrap_err();
    assert!(error.contains("revoked"), "{error}");
    assert!(
        exchange(alice_key, IdentityCommand::Save, "alice", 4446, 92, &[]).is_ok(),
        "unchanged alice session must remain valid when only bob is revoked"
    );

    // Un-revoking bob does not resurrect his old session; a fresh session works.
    write_identity_config(&config_path, &config)?;
    let error = exchange(
        bob_key,
        IdentityCommand::Snapshot,
        "bob",
        bob_session,
        93,
        &baseline,
    )
    .unwrap_err();
    assert!(
        error.contains("invalidated") || error.contains("session"),
        "un-revoked old session must stay invalidated: {error}"
    );
    assert!(
        exchange(
            bob_key,
            IdentityCommand::Snapshot,
            "bob",
            6667,
            93,
            &baseline
        )
        .is_ok()
    );

    // Malformed reload fails closed and keeps the previous policy internally;
    // fixing the file resumes service.
    let valid_bytes = std::fs::read(&config_path)?;
    std::fs::write(&config_path, b"{malformed identity config")?;
    let error = exchange(
        alice_key,
        IdentityCommand::Snapshot,
        "alice",
        4446,
        93,
        &baseline,
    )
    .unwrap_err();
    assert!(error.contains("config reload failed"), "{error}");
    std::fs::write(&config_path, &valid_bytes)?;
    assert!(
        exchange(
            alice_key,
            IdentityCommand::Snapshot,
            "alice",
            4446,
            93,
            &baseline
        )
        .is_ok()
    );

    let audit_path = root.path().join("identities.json.audit.json");
    let audit: serde_json::Value = serde_json::from_slice(&std::fs::read(&audit_path)?)?;
    for reason in [
        "capability_denied",
        "spoofed_identity",
        "unknown_identity",
        "session_invalidated",
        "revoked_identity",
        "config_reload_failed",
    ] {
        assert!(
            audit["denied_by_reason"][reason].as_u64().unwrap_or(0) >= 1,
            "missing audit reason {reason}: {audit}"
        );
    }
    assert!(audit["reloads_ok"].as_u64().unwrap_or(0) >= 5);
    assert!(audit["reloads_failed"].as_u64().unwrap_or(0) >= 1);
    assert!(audit["sessions_invalidated"].as_u64().unwrap_or(0) >= 3);
    assert!(audit["allowed_total"].as_u64().unwrap_or(0) > 0);
    assert!(audit["denied_total"].as_u64().unwrap_or(0) > 0);
    Ok(())
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one TLS identity scenario covers remote CLI policy denials, certificate binding, explicit-session invalidation on downgrade/revocation, malformed reload and audit counters"
)]
fn identity_tls_remote_commands_reload_and_certificate_binding()
-> Result<(), Box<dyn std::error::Error>> {
    let root = TempRoot::new("identity-tls")?;
    let package = prepare_package(root.path())?;
    let server_dir = root.path().join("tls-server");
    write_server_identity(&server_dir, None)?;
    let client_dir = root.path().join("tls-client");
    write_client_identity(&client_dir, None)?;
    let server_dir_text = server_dir.to_str().ok_or("non-UTF-8 server dir")?;
    let keys = [
        ("alice", 0xa1_u8, ReplicationKey::from_bytes([0xa1; 32])),
        ("bob", 0xb2_u8, ReplicationKey::from_bytes([0xb2; 32])),
        ("carol", 0xc3_u8, ReplicationKey::from_bytes([0xc3; 32])),
        ("dave", 0xd4_u8, ReplicationKey::from_bytes([0xd4; 32])),
    ];
    for (name, seed, _) in &keys {
        write_identity_key(&root.path().join(format!("{name}.key")), *seed)?;
    }
    let alice_key = &keys[0].2;
    let alice_key_path = root.path().join("alice.key");
    let bob_key_path = root.path().join("bob.key");
    let carol_key_path = root.path().join("carol.key");
    let dave_key_path = root.path().join("dave.key");
    let alice_fingerprint = certificate_fingerprint_of(&client_dir)?;
    let wrong_fingerprint = certificate_fingerprint_hex(b"not the client certificate");
    let base_identities = || {
        vec![
            identity_entry("alice", "controller", "alice.key", Some(&alice_fingerprint)),
            identity_entry("bob", "spectator", "bob.key", None),
            identity_entry("carol", "observer", "carol.key", None),
            identity_entry("dave", "controller", "dave.key", Some(&wrong_fingerprint)),
        ]
    };
    let config_path = root.path().join("identities.json");
    write_identity_config(&config_path, &identity_config(base_identities(), &[]))?;
    let config_text = config_path.to_str().ok_or("non-UTF-8 identity config")?;
    let (_server, address) = start_server_strict_env(
        &package,
        &["--tls", server_dir_text, "--epoch", "81"],
        &[("VOXY_SERVER_IDENTITIES", config_text)],
    )?;
    let alice_epoch_path = client_dir.join("identity.alice.epoch");
    let alice_watermark_path = client_dir.join("identity.alice.watermark");

    // Alice (controller, matching certificate fingerprint) can watch/save/send.
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(status.success(), "alice watch failed: {stderr}");
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    assert_eq!(
        PersistentClientEpoch::load(&alice_epoch_path, Some(alice_key))?.epoch(),
        81
    );
    let alice_slot = root.path().join("alice.slot");
    let (status, _stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["save", alice_slot.to_str().unwrap()],
        &[],
    )?;
    assert!(status.success(), "alice save failed: {stderr}");
    assert!(alice_slot.exists());
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["send", "1", "right"],
        &[],
    )?;
    assert!(status.success(), "alice send failed: {stderr}");
    let sent: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(sent["accepted"], 1);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (status, stdout, stderr) = remote_identity(
            &client_dir,
            address,
            "alice",
            &alice_key_path,
            &["applied"],
            &[],
        )?;
        assert!(status.success(), "alice applied failed: {stderr}");
        let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
        if applied["sequence"] == 1 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "server did not apply alice input"
        );
        thread::sleep(Duration::from_millis(20));
    }

    // Bob (spectator, same TLS certificate but a different identity key) can
    // watch/apply but save/send are denied before any slot/watermark/input state.
    let bob_watermark_path = client_dir.join("identity.bob.watermark");
    let bob_slot = root.path().join("bob.slot");
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "bob",
        &bob_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(status.success(), "bob watch failed: {stderr}");
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());
    let bob_watermark = std::fs::read(&bob_watermark_path)?;
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "bob",
        &bob_key_path,
        &["save", bob_slot.to_str().unwrap()],
        &[],
    )?;
    assert!(
        !status.success(),
        "bob save unexpectedly succeeded: {stdout}"
    );
    assert!(stdout.trim().is_empty());
    assert!(
        stderr.contains("lacks capability") && stderr.contains("save"),
        "unexpected bob save denial: {stderr}"
    );
    assert!(!bob_slot.exists());
    assert_eq!(std::fs::read(&bob_watermark_path)?, bob_watermark);
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "bob",
        &bob_key_path,
        &["send", "2", "left"],
        &[],
    )?;
    assert!(
        !status.success(),
        "bob send unexpectedly succeeded: {stdout}"
    );
    assert!(
        stderr.contains("lacks capability") && stderr.contains("send"),
        "unexpected bob send denial: {stderr}"
    );
    assert_eq!(std::fs::read(&bob_watermark_path)?, bob_watermark);
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "bob",
        &bob_key_path,
        &["applied"],
        &[],
    )?;
    assert!(status.success(), "bob applied failed: {stderr}");
    let applied: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert_eq!(
        applied["sequence"], 1,
        "unauthorized bob send advanced input"
    );

    // Carol (observer) may only watch; save denied.
    let (status, _stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "carol",
        &carol_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(status.success(), "carol watch failed: {stderr}");
    let carol_slot = root.path().join("carol.slot");
    let (status, _stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "carol",
        &carol_key_path,
        &["save", carol_slot.to_str().unwrap()],
        &[],
    )?;
    assert!(!status.success());
    assert!(!carol_slot.exists());
    assert!(stderr.contains("lacks capability"), "{stderr}");

    // Spoofed identity, unknown identity and certificate-fingerprint mismatch
    // use fresh client directories so identity-bound state files cannot mask
    // the server-side authorization errors.
    let spoof_dir = root.path().join("client-spoof");
    write_client_identity(&spoof_dir, None)?;
    let (status, _stdout, stderr) = remote_identity(
        &spoof_dir,
        address,
        "bob",
        &alice_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(!status.success());
    assert!(
        stderr.contains("request authentication failed"),
        "unexpected spoofed identity error: {stderr}"
    );
    let unknown_dir = root.path().join("client-unknown");
    write_client_identity(&unknown_dir, None)?;
    let (status, _stdout, stderr) = remote_identity(
        &unknown_dir,
        address,
        "mallory",
        &alice_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(!status.success());
    assert!(stderr.contains("unknown identity"), "{stderr}");
    let dave_dir = root.path().join("client-dave");
    write_client_identity(&dave_dir, None)?;
    let (status, _stdout, stderr) = remote_identity(
        &dave_dir,
        address,
        "dave",
        &dave_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(!status.success());
    assert!(
        stderr.contains("fingerprint mismatch"),
        "unexpected fingerprint error: {stderr}"
    );

    // Explicit-session hot reload: downgrade alice controller -> observer.
    // Existing session/epoch is invalidated; no output/state advances; a fresh
    // session observes the downgraded role and advanced epoch.
    let (status, _stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "4242")],
    )?;
    assert!(status.success(), "explicit alice watch failed: {stderr}");
    let epoch_before = std::fs::read(&alice_epoch_path)?;
    let watermark_before = std::fs::read(&alice_watermark_path)?;
    let mut downgraded = base_identities();
    downgraded[0] = identity_entry("alice", "observer", "alice.key", Some(&alice_fingerprint));
    write_identity_config(&config_path, &identity_config(downgraded.clone(), &[]))?;
    let downgraded_slot = root.path().join("downgraded.slot");
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["save", downgraded_slot.to_str().unwrap()],
        &[("VOXY_CLIENT_SESSION", "4242")],
    )?;
    assert!(
        !status.success(),
        "stale session save unexpectedly succeeded"
    );
    assert!(stdout.trim().is_empty());
    assert!(
        stderr.contains("invalidated") || stderr.contains("session"),
        "unexpected downgrade error: {stderr}"
    );
    assert!(!downgraded_slot.exists());
    assert_eq!(std::fs::read(&alice_epoch_path)?, epoch_before);
    assert_eq!(std::fs::read(&alice_watermark_path)?, watermark_before);
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "4242")],
    )?;
    assert!(
        !status.success(),
        "stale session watch unexpectedly succeeded: {stderr}"
    );
    assert!(stdout.trim().is_empty());
    assert_eq!(std::fs::read(&alice_epoch_path)?, epoch_before);
    assert_eq!(std::fs::read(&alice_watermark_path)?, watermark_before);
    // Fresh implicit session under observer role: watch succeeds, save denied.
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(status.success(), "fresh observer watch failed: {stderr}");
    let _: serde_json::Value = serde_json::from_str(stdout.trim())?;
    let fresh_epoch = PersistentClientEpoch::load(&alice_epoch_path, Some(alice_key))?.epoch();
    assert!(
        fresh_epoch > 81,
        "reload must advance identity epoch: {fresh_epoch}"
    );
    let observer_slot = root.path().join("observer.slot");
    let (status, _stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["save", observer_slot.to_str().unwrap()],
        &[],
    )?;
    assert!(!status.success());
    assert!(!observer_slot.exists());
    assert!(stderr.contains("lacks capability"), "{stderr}");

    // Revoke alice: old and new sessions rejected; no epoch/watermark movement.
    let epoch_before_revoke = std::fs::read(&alice_epoch_path)?;
    write_identity_config(
        &config_path,
        &identity_config(downgraded.clone(), &["alice"]),
    )?;
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(!status.success());
    assert!(stdout.trim().is_empty());
    assert!(
        stderr.contains("revoked"),
        "unexpected revoke error: {stderr}"
    );
    assert_eq!(std::fs::read(&alice_epoch_path)?, epoch_before_revoke);
    // Un-revoke; stale explicit session remains invalidated, fresh session works.
    write_identity_config(&config_path, &identity_config(downgraded, &[]))?;
    let (status, _stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[("VOXY_CLIENT_SESSION", "4242")],
    )?;
    assert!(!status.success());
    assert!(
        stderr.contains("invalidated") || stderr.contains("session"),
        "{stderr}"
    );
    let (status, _stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(status.success(), "unrevoked fresh watch failed: {stderr}");

    // Malformed reload fails closed until the file is fixed.
    let valid_bytes = std::fs::read(&config_path)?;
    std::fs::write(&config_path, b"{broken identity config")?;
    let (status, stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(!status.success());
    assert!(stdout.trim().is_empty());
    assert!(
        stderr.contains("config reload failed"),
        "unexpected malformed reload error: {stderr}"
    );
    std::fs::write(&config_path, &valid_bytes)?;
    let (status, _stdout, stderr) = remote_identity(
        &client_dir,
        address,
        "alice",
        &alice_key_path,
        &["watch", "1", "0"],
        &[],
    )?;
    assert!(status.success(), "watch after reload fix failed: {stderr}");

    // Identity selection also works through environment variables without
    // explicit CLI flags.
    let (status, stdout, stderr) = remote_with_env(
        &client_dir,
        address,
        &["watch", "1", "0"],
        &[
            ("VOXY_CLIENT_IDENTITY", "bob"),
            (
                "VOXY_CLIENT_IDENTITY_KEY",
                bob_key_path.to_str().ok_or("non-UTF-8 bob key path")?,
            ),
        ],
    )?;
    assert!(
        status.success(),
        "environment-selected identity watch failed: {stderr}"
    );
    let watch: serde_json::Value = serde_json::from_str(stdout.trim())?;
    assert!(watch["tick"].as_u64().is_some());

    let audit_path = root.path().join("identities.json.audit.json");
    let audit: serde_json::Value = serde_json::from_slice(&std::fs::read(&audit_path)?)?;
    for reason in [
        "capability_denied",
        "session_invalidated",
        "revoked_identity",
        "certificate_mismatch",
        "spoofed_identity",
        "unknown_identity",
        "config_reload_failed",
    ] {
        assert!(
            audit["denied_by_reason"][reason].as_u64().unwrap_or(0) >= 1,
            "missing audit reason {reason}: {audit}"
        );
    }
    assert!(audit["reloads_ok"].as_u64().unwrap_or(0) >= 3);
    assert!(audit["reloads_failed"].as_u64().unwrap_or(0) >= 1);
    assert!(audit["sessions_invalidated"].as_u64().unwrap_or(0) >= 1);
    assert!(audit["allowed_total"].as_u64().unwrap_or(0) > 0);
    Ok(())
}

#[test]
fn identity_config_startup_validation_fails_before_ready() -> Result<(), Box<dyn std::error::Error>>
{
    let root = TempRoot::new("identity-startup")?;
    let package = prepare_package(root.path())?;
    write_identity_key(&root.path().join("alice.key"), 0xa1)?;
    write_identity_key(&root.path().join("bob.key"), 0xb2)?;
    let check =
        |label: &str, path: &Path, expected: &str| -> Result<(), Box<dyn std::error::Error>> {
            let path_text = path.to_str().ok_or("non-UTF-8 identity config")?;
            let (status, output) = failing_startup(
                &package,
                &["127.0.0.1:0", "--local-input", "--identities", path_text],
            )?;
            assert!(!status.success(), "{label} unexpectedly started: {output}");
            assert!(
                !output.contains(READY_PREFIX),
                "{label} reported READY: {output}"
            );
            assert!(
                output.contains(expected),
                "{label} missing diagnostic '{expected}': {output}"
            );
            Ok(())
        };

    let malformed = root.path().join("malformed.json");
    std::fs::write(&malformed, b"{not json")?;
    check("malformed json", &malformed, "invalid JSON")?;

    let missing_key = root.path().join("missing-key.json");
    write_identity_config(
        &missing_key,
        &identity_config(
            vec![identity_entry("alice", "controller", "absent.key", None)],
            &[],
        ),
    )?;
    check("missing key file", &missing_key, "absent.key")?;

    let unknown_role = root.path().join("unknown-role.json");
    write_identity_config(
        &unknown_role,
        &identity_config(
            vec![identity_entry("alice", "ghost", "alice.key", None)],
            &[],
        ),
    )?;
    check("unknown role", &unknown_role, "unknown role")?;

    let duplicate = root.path().join("duplicate.json");
    write_identity_config(
        &duplicate,
        &identity_config(
            vec![
                identity_entry("alice", "controller", "alice.key", None),
                identity_entry("bob", "spectator", "alice.key", None),
            ],
            &[],
        ),
    )?;
    check("duplicate key", &duplicate, "same auth key")?;

    let missing_path = root.path().join("does-not-exist.json");
    check("missing config", &missing_path, "could not read config")?;

    // Missing --identities value is a usage error (never READY).
    let (status, output) =
        failing_startup(&package, &["127.0.0.1:0", "--local-input", "--identities"])?;
    assert!(!status.success());
    assert!(!output.contains(READY_PREFIX));
    Ok(())
}
