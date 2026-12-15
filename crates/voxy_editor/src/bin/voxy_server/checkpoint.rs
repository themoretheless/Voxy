//! Capture a portable game at a fixed-step boundary, only on demand. Multiple
//! requests pending at that boundary share one immutable serialized checkpoint.
use super::{Auth, HeadlessGame, MAX_CONCURRENT_REQUESTS, MAX_SNAPSHOT_BYTES, Result};
use std::io::Write;
use std::sync::{Arc, mpsc};
use std::time::Duration;
use voxy_scene::{
    AuthenticatedRecordKind, NonceWatermark, PersistentWatermark, ReplicationKey,
    SCOPED_CHECKPOINT_REPLY_HEADER, ScopedRecord, authenticated_prefix_u64,
    read_authenticated_record, read_scoped_record, scoped_record_scope, write_authenticated_record,
    write_scoped_record,
};

pub(super) const HEADER: [u8; 5] = *b"VXSG\x01";
const PREFIX_BYTES: usize = 24;

struct Image {
    tick: u64,
    applied: (u64, u64),
    bytes: Vec<u8>,
}

type Answer = std::result::Result<Arc<Image>, &'static str>;
pub(super) struct Request(mpsc::SyncSender<Answer>);

pub(super) fn answer_pending(
    inbox: &mpsc::Receiver<Request>,
    game: &HeadlessGame,
    applied: (u64, u64),
) {
    let Ok(first) = inbox.try_recv() else { return };
    let result = match game.portable_checkpoint() {
        Ok(bytes) if !bytes.is_empty() && bytes.len() <= MAX_SNAPSHOT_BYTES => {
            Ok(Arc::new(Image {
                tick: game.fixed_ticks(),
                applied,
                bytes,
            }))
        }
        Ok(_) => Err("checkpoint exceeds server budget"),
        Err(error) => {
            eprintln!("VOXY SERVER capture failed: {error}");
            Err("game checkpoint unavailable")
        }
    };
    for Request(tx) in std::iter::once(first)
        .chain(inbox.try_iter())
        .take(MAX_CONCURRENT_REQUESTS)
    {
        let _ = tx.try_send(result.clone());
    }
}

fn capture_reply(inbox: &mpsc::SyncSender<Request>) -> Result<Arc<Image>> {
    let (tx, rx) = mpsc::sync_channel(1);
    inbox
        .try_send(Request(tx))
        .map_err(|_| "checkpoint service busy")?;
    let image = rx.recv_timeout(Duration::from_secs(3))??;
    Ok(image)
}

pub(super) fn write_reply(
    writer: &mut impl Write,
    inbox: &mpsc::SyncSender<Request>,
    auth: Option<&Auth>,
) -> Result<()> {
    let image = capture_reply(inbox)?;
    write_frame(
        writer,
        image.tick,
        image.applied,
        &image.bytes,
        auth,
        MAX_SNAPSHOT_BYTES,
    )
}

pub(super) fn write_scoped_reply(
    writer: &mut impl Write,
    inbox: &mpsc::SyncSender<Request>,
    auth: Option<&Auth>,
    session_id: u64,
    epoch: u64,
) -> Result<()> {
    let image = capture_reply(inbox)?;
    write_scoped_frame(
        writer,
        image.tick,
        image.applied,
        &image.bytes,
        session_id,
        epoch,
        auth,
        MAX_SNAPSHOT_BYTES,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "checkpoint wire fields mirror the scoped record prefix"
)]
fn write_scoped_frame(
    writer: &mut impl Write,
    tick: u64,
    applied: (u64, u64),
    bytes: &[u8],
    session_id: u64,
    epoch: u64,
    auth: Option<&Auth>,
    max_bytes: usize,
) -> Result<()> {
    if bytes.is_empty() {
        return Err("invalid checkpoint length".into());
    }
    if let Some(auth) = auth {
        let family = prefix(tick, applied);
        write_scoped_record(
            writer,
            ScopedRecord {
                kind: AuthenticatedRecordKind::ScopedCheckpoint,
                session_id,
                epoch,
                family_prefix: &family,
                payload: bytes,
            },
            auth.next_nonce()?,
            &auth.key,
            max_bytes,
        )?;
    } else {
        writer.write_all(&SCOPED_CHECKPOINT_REPLY_HEADER)?;
        writer.write_all(&session_id.to_be_bytes())?;
        writer.write_all(&epoch.to_be_bytes())?;
        for value in [tick, applied.0, applied.1] {
            writer.write_all(&value.to_be_bytes())?;
        }
        writer.write_all(&u32::try_from(bytes.len())?.to_be_bytes())?;
        writer.write_all(bytes)?;
    }
    Ok(())
}

fn prefix(tick: u64, applied: (u64, u64)) -> [u8; PREFIX_BYTES] {
    let mut prefix = [0; PREFIX_BYTES];
    prefix[..8].copy_from_slice(&tick.to_be_bytes());
    prefix[8..16].copy_from_slice(&applied.0.to_be_bytes());
    prefix[16..].copy_from_slice(&applied.1.to_be_bytes());
    prefix
}

fn write_frame(
    writer: &mut impl Write,
    tick: u64,
    applied: (u64, u64),
    bytes: &[u8],
    auth: Option<&Auth>,
    max_bytes: usize,
) -> Result<()> {
    if let Some(auth) = auth {
        write_authenticated_record(
            writer,
            AuthenticatedRecordKind::Checkpoint,
            &prefix(tick, applied),
            auth.next_nonce()?,
            bytes,
            &auth.key,
            max_bytes,
        )?;
    } else {
        writer.write_all(&HEADER)?;
        for value in [tick, applied.0, applied.1] {
            writer.write_all(&value.to_be_bytes())?;
        }
        writer.write_all(&u32::try_from(bytes.len())?.to_be_bytes())?;
        writer.write_all(bytes)?;
    }
    Ok(())
}

#[cfg(feature = "remote-sessions")]
#[derive(Debug)]
struct Reply {
    tick: u64,
    sequence: u64,
    applied: u64,
    bytes: Vec<u8>,
    nonce: Option<u64>,
}

#[cfg(feature = "remote-sessions")]
fn read_frame(
    reader: &mut impl std::io::Read,
    auth: Option<&ReplicationKey>,
    watermark: &mut NonceWatermark,
) -> Result<Reply> {
    match auth {
        Some(key) => {
            let record = read_authenticated_record(
                reader,
                AuthenticatedRecordKind::Checkpoint,
                MAX_SNAPSHOT_BYTES,
            )?;
            watermark.accept_record(key, AuthenticatedRecordKind::Checkpoint, &record)?;
            if record.payload.is_empty() {
                return Err("invalid checkpoint length".into());
            }
            Ok(Reply {
                tick: authenticated_prefix_u64(&record.prefix, 0)?,
                sequence: authenticated_prefix_u64(&record.prefix, 8)?,
                applied: authenticated_prefix_u64(&record.prefix, 16)?,
                nonce: Some(record.nonce),
                bytes: record.payload,
            })
        }
        None => {
            let mut header = [0; 5];
            reader.read_exact(&mut header)?;
            if header != HEADER {
                return Err("unexpected checkpoint version".into());
            }
            let mut number = || -> std::io::Result<u64> {
                let mut bytes = [0; 8];
                reader.read_exact(&mut bytes)?;
                Ok(u64::from_be_bytes(bytes))
            };
            let (tick, sequence, applied) = (number()?, number()?, number()?);
            let mut len = [0; 4];
            reader.read_exact(&mut len)?;
            let size = u32::from_be_bytes(len) as usize;
            if size == 0 || size > MAX_SNAPSHOT_BYTES {
                return Err("invalid checkpoint length".into());
            }
            let mut bytes = vec![0u8; size];
            reader.read_exact(&mut bytes)?;
            Ok(Reply {
                tick,
                sequence,
                applied,
                bytes,
                nonce: None,
            })
        }
    }
}

#[cfg(feature = "remote-sessions")]
fn read_verified_reply(
    reader: &mut impl std::io::Read,
    auth: Option<&ReplicationKey>,
    watermark: Option<&PersistentWatermark>,
) -> Result<Reply> {
    match auth {
        Some(key) => {
            let watermark =
                watermark.ok_or("keyed checkpoint reply requires a replay watermark")?;
            let mut local = NonceWatermark::from_last(watermark.last());
            read_frame(reader, Some(key), &mut local)
        }
        None => read_frame(reader, None, &mut NonceWatermark::new()),
    }
}

#[cfg(feature = "remote-sessions")]
pub(super) fn receive(
    reader: &mut impl std::io::Read,
    path: &std::path::Path,
    auth: Option<&ReplicationKey>,
    watermark: Option<&mut PersistentWatermark>,
) -> Result<serde_json::Value> {
    let reply = read_verified_reply(reader, auth, watermark.as_deref())?;
    let size = reply.bytes.len();
    let slot = voxy_player::desktop::save::Slot::<voxy_editor::EditorCamera>::decode(&reply.bytes)?;
    let (tick, sequence, applied) = (reply.tick, reply.sequence, reply.applied);
    if slot.ticks != tick || applied > tick || (sequence == 0) != (applied == 0) {
        return Err("checkpoint tick and input acknowledgement disagree".into());
    }
    if auth.is_some() {
        let watermark = watermark.ok_or("keyed checkpoint reply requires a replay watermark")?;
        let nonce = reply
            .nonce
            .ok_or("keyed checkpoint reply is missing its replay nonce")?;
        watermark.accept(nonce)?;
    }
    voxy_assets::save_atomic_new_file(path, &reply.bytes, MAX_SNAPSHOT_BYTES)?;
    Ok(
        serde_json::json!({"tick":tick,"sequence":sequence,"applied":applied,
        "blake3":blake3::hash(&reply.bytes).to_string(),"bytes":size,"scene":slot.scene_path}),
    )
}

#[cfg(feature = "remote-sessions")]
fn finish_checkpoint(
    path: &std::path::Path,
    bytes: &[u8],
    tick: u64,
    sequence: u64,
    applied: u64,
) -> Result<serde_json::Value> {
    let slot = voxy_player::desktop::save::Slot::<voxy_editor::EditorCamera>::decode(bytes)?;
    if slot.ticks != tick || applied > tick || (sequence == 0) != (applied == 0) {
        return Err("checkpoint tick and input acknowledgement disagree".into());
    }
    let size = bytes.len();
    voxy_assets::save_atomic_new_file(path, bytes, MAX_SNAPSHOT_BYTES)?;
    Ok(
        serde_json::json!({"tick":tick,"sequence":sequence,"applied":applied,
        "blake3":blake3::hash(bytes).to_string(),"bytes":size,"scene":slot.scene_path}),
    )
}

#[cfg(feature = "remote-sessions")]
pub(super) fn receive_scoped(
    reader: &mut impl std::io::Read,
    path: &std::path::Path,
    auth: Option<&ReplicationKey>,
    watermark: Option<&mut PersistentWatermark>,
    epoch_state: &mut super::remote::ClientEpoch,
    expected_session: u64,
) -> Result<serde_json::Value> {
    if expected_session == 0 {
        return Err("invalid replication session id".into());
    }
    match auth {
        Some(key) => {
            let watermark =
                watermark.ok_or("keyed checkpoint reply requires a replay watermark")?;
            let (server_epoch, record) = read_scoped_record(
                reader,
                AuthenticatedRecordKind::ScopedCheckpoint,
                expected_session,
                key,
                MAX_SNAPSHOT_BYTES,
            )?;
            if epoch_state.epoch() != 0 && server_epoch < epoch_state.epoch() {
                return Err(format!(
                    "stale server epoch {server_epoch}; persisted client epoch is {}",
                    epoch_state.epoch()
                )
                .into());
            }
            let (_, _, family) = scoped_record_scope(&record.prefix)?;
            let tick = authenticated_prefix_u64(family, 0)?;
            let sequence = authenticated_prefix_u64(family, 8)?;
            let applied = authenticated_prefix_u64(family, 16)?;
            if record.payload.is_empty() {
                return Err("invalid checkpoint length".into());
            }
            let mut local = NonceWatermark::from_last(watermark.last());
            local.accept_record(key, AuthenticatedRecordKind::ScopedCheckpoint, &record)?;
            // Validate slot/ticks before persisting epoch/watermark or writing.
            let slot = voxy_player::desktop::save::Slot::<voxy_editor::EditorCamera>::decode(
                &record.payload,
            )?;
            if slot.ticks != tick || applied > tick || (sequence == 0) != (applied == 0) {
                return Err("checkpoint tick and input acknowledgement disagree".into());
            }
            epoch_state.accept(server_epoch)?;
            watermark.accept(local.last().ok_or("missing authenticated nonce")?)?;
            finish_checkpoint(path, &record.payload, tick, sequence, applied)
        }
        None => {
            let mut header = [0; 5];
            reader.read_exact(&mut header)?;
            if header != SCOPED_CHECKPOINT_REPLY_HEADER {
                return Err("unexpected scoped checkpoint reply header".into());
            }
            let mut number = || -> std::io::Result<u64> {
                let mut bytes = [0; 8];
                reader.read_exact(&mut bytes)?;
                Ok(u64::from_be_bytes(bytes))
            };
            let session = number()?;
            let server_epoch = number()?;
            let tick = number()?;
            let sequence = number()?;
            let applied = number()?;
            if session != expected_session {
                return Err("replication session mismatch".into());
            }
            if server_epoch == 0 {
                return Err("invalid server epoch".into());
            }
            if epoch_state.epoch() != 0 && server_epoch < epoch_state.epoch() {
                return Err(format!(
                    "stale server epoch {server_epoch}; persisted client epoch is {}",
                    epoch_state.epoch()
                )
                .into());
            }
            let mut len = [0; 4];
            reader.read_exact(&mut len)?;
            let size = u32::from_be_bytes(len) as usize;
            if size == 0 || size > MAX_SNAPSHOT_BYTES {
                return Err("invalid checkpoint length".into());
            }
            let mut bytes = vec![0u8; size];
            reader.read_exact(&mut bytes)?;
            let slot =
                voxy_player::desktop::save::Slot::<voxy_editor::EditorCamera>::decode(&bytes)?;
            if slot.ticks != tick || applied > tick || (sequence == 0) != (applied == 0) {
                return Err("checkpoint tick and input acknowledgement disagree".into());
            }
            epoch_state.accept(server_epoch)?;
            finish_checkpoint(path, &bytes, tick, sequence, applied)
        }
    }
}

#[cfg(all(test, feature = "remote-sessions"))]
mod tests {
    use super::*;
    use voxy_scene::{
        AUTHENTICATED_CHECKPOINT_HEADER, authenticated_record_overhead, write_authenticated_record,
    };

    fn key() -> ReplicationKey {
        ReplicationKey::from_bytes([0x4d; 32])
    }

    fn prefix(tick: u64, applied: (u64, u64)) -> [u8; PREFIX_BYTES] {
        super::prefix(tick, applied)
    }

    fn keyed_frame(tick: u64, applied: (u64, u64), payload: &[u8], auth: &Auth) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_frame(
            &mut bytes,
            tick,
            applied,
            payload,
            Some(auth),
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();
        bytes
    }

    fn legacy_frame(tick: u64, applied: (u64, u64), payload: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, tick, applied, payload, None, MAX_SNAPSHOT_BYTES).unwrap();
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

    fn read(
        bytes: &[u8],
        auth: Option<&ReplicationKey>,
        watermark: &mut NonceWatermark,
    ) -> Result<Reply> {
        let mut reader = bytes;
        read_frame(&mut reader, auth, watermark)
    }

    #[test]
    fn authenticated_checkpoint_roundtrips_and_rejects_replay_and_legacy_mixups() {
        let key = key();
        let auth = Auth::new(key.clone());
        let payload = b"slot-payload-bytes";
        let bytes = keyed_frame(7, (2, 6), payload, &auth);
        assert!(bytes.starts_with(&AUTHENTICATED_CHECKPOINT_HEADER));
        assert_eq!(
            bytes.len(),
            authenticated_record_overhead(PREFIX_BYTES) + payload.len()
        );
        let mut watermark = NonceWatermark::new();
        let reply = read(&bytes, Some(&key), &mut watermark).unwrap();
        assert_eq!((reply.tick, reply.sequence, reply.applied), (7, 2, 6));
        assert_eq!(reply.bytes, payload);
        let error = read(&bytes, Some(&key), &mut watermark).unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "unexpected replay error: {error}"
        );

        let legacy = legacy_frame(8, (3, 5), b"legacy-payload");
        assert!(legacy.starts_with(&HEADER));
        let mut legacy_watermark = NonceWatermark::new();
        let reply = read(&legacy, None, &mut legacy_watermark).unwrap();
        assert_eq!((reply.tick, reply.sequence, reply.applied), (8, 3, 5));
        assert_eq!(reply.bytes, b"legacy-payload");
        assert_eq!(legacy_watermark.last(), None);

        assert!(read(&bytes, None, &mut NonceWatermark::new()).is_err());
        assert!(read(&legacy, Some(&key), &mut NonceWatermark::new()).is_err());
    }

    #[test]
    fn authenticated_checkpoint_rejects_tamper_wrong_key_domain_and_bad_frames() {
        let key = key();
        let other = ReplicationKey::from_bytes([0x4e; 32]);
        let auth = Auth::new(key.clone());
        let payload = b"slot-payload-bytes";
        let bytes = keyed_frame(7, (2, 6), payload, &auth);
        let wire_prefix = prefix(7, (2, 6));
        let overhead = authenticated_record_overhead(PREFIX_BYTES);
        let header_len = AUTHENTICATED_CHECKPOINT_HEADER.len();
        let offset_prefix = header_len;
        let offset_nonce = offset_prefix + PREFIX_BYTES;
        let offset_tag = offset_nonce + 8;
        let offset_payload = overhead;
        assert_eq!(overhead, offset_payload);

        for (name, index) in [
            ("prefix", offset_prefix),
            ("nonce", offset_nonce),
            ("tag", offset_tag),
            ("payload", offset_payload),
        ] {
            let mut tampered = bytes.clone();
            tampered[index] ^= 0x01;
            let mut watermark = NonceWatermark::new();
            assert!(
                read(&tampered, Some(&key), &mut watermark).is_err(),
                "{name} tamper must be rejected"
            );
            assert_eq!(watermark.last(), None);
        }
        let mut watermark = NonceWatermark::new();
        assert!(read(&bytes, Some(&other), &mut watermark).is_err());
        assert_eq!(watermark.last(), None);

        let wrong_domain = key
            .sign_record(
                AuthenticatedRecordKind::Prediction,
                1,
                &wire_prefix,
                payload,
            )
            .unwrap();
        let raw = raw_record(
            AUTHENTICATED_CHECKPOINT_HEADER,
            &wire_prefix,
            1,
            &wrong_domain.tag,
            payload,
        );
        assert!(read(&raw, Some(&key), &mut NonceWatermark::new()).is_err());

        for cut in 0..bytes.len() {
            assert!(
                read(&bytes[..cut], Some(&key), &mut NonceWatermark::new()).is_err(),
                "truncated checkpoint at {cut} must fail"
            );
        }
        assert!(
            read(
                &bytes[..bytes.len() - 1],
                Some(&key),
                &mut NonceWatermark::new()
            )
            .is_err()
        );
        let mut too_small = Vec::new();
        assert!(
            write_frame(
                &mut too_small,
                7,
                (2, 6),
                payload,
                Some(&auth),
                bytes.len() - 1
            )
            .is_err()
        );
        assert!(too_small.is_empty());

        // Empty payloads are rejected after authentication.
        let mut empty = Vec::new();
        write_authenticated_record(
            &mut empty,
            AuthenticatedRecordKind::Checkpoint,
            &wire_prefix,
            2,
            b"",
            &key,
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();
        assert!(read(&empty, Some(&key), &mut NonceWatermark::new()).is_err());

        // Legacy writer output is rejected by a keyed reader and vice versa.
        let legacy = legacy_frame(7, (2, 6), payload);
        assert!(read(&legacy, Some(&key), &mut NonceWatermark::new()).is_err());
        assert!(read(&bytes, None, &mut NonceWatermark::new()).is_err());
    }

    #[test]
    fn checkpoint_server_reply_writes_authenticated_record() {
        let key = key();
        let auth = Auth::new(key.clone());
        let payload = b"checkpoint-server-reply";
        let (inbox, requests) = mpsc::sync_channel(4);
        let responder = std::thread::spawn(move || {
            let Request(answer) = requests.recv().unwrap();
            answer
                .send(Ok(Arc::new(Image {
                    tick: 12,
                    applied: (3, 11),
                    bytes: payload.to_vec(),
                })))
                .unwrap();
        });
        let mut bytes = Vec::new();
        write_reply(&mut bytes, &inbox, Some(&auth)).unwrap();
        responder.join().unwrap();
        assert!(bytes.starts_with(&AUTHENTICATED_CHECKPOINT_HEADER));
        let mut watermark = NonceWatermark::new();
        let reply = read(&bytes, Some(&key), &mut watermark).unwrap();
        assert_eq!((reply.tick, reply.sequence, reply.applied), (12, 3, 11));
        assert_eq!(reply.bytes, payload);

        let (inbox, requests) = mpsc::sync_channel(4);
        let responder = std::thread::spawn(move || {
            let Request(answer) = requests.recv().unwrap();
            answer
                .send(Ok(Arc::new(Image {
                    tick: 13,
                    applied: (4, 13),
                    bytes: b"legacy-server-reply".to_vec(),
                })))
                .unwrap();
        });
        let mut legacy = Vec::new();
        write_reply(&mut legacy, &inbox, None).unwrap();
        responder.join().unwrap();
        assert!(legacy.starts_with(&HEADER));
        let reply = read(&legacy, None, &mut NonceWatermark::new()).unwrap();
        assert_eq!((reply.tick, reply.sequence, reply.applied), (13, 4, 13));
    }

    fn temp_watermark_path(name: &str) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "voxy-checkpoint-watermark-{}-{unique}-{name}",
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
    fn authenticated_checkpoint_replay_is_rejected_across_invocations() {
        let key = key();
        let auth = Auth::new(key.clone());
        let path = temp_watermark_path("replay");
        let payload = b"slot-payload-bytes";
        let frame = keyed_frame(7, (2, 6), payload, &auth);

        let mut persistent = PersistentWatermark::load(&path, &key).unwrap();
        let reply =
            read_verified_reply(&mut frame.as_slice(), Some(&key), Some(&persistent)).unwrap();
        let nonce = reply.nonce.ok_or("missing keyed nonce").unwrap();
        persistent.accept(nonce).unwrap();
        let stored = std::fs::read(&path).unwrap();
        drop(persistent);

        let mut reloaded = PersistentWatermark::load(&path, &key).unwrap();
        assert_eq!(reloaded.last(), Some(nonce));
        let error =
            read_verified_reply(&mut frame.as_slice(), Some(&key), Some(&reloaded)).unwrap_err();
        assert!(
            error.to_string().contains("replay"),
            "unexpected error: {error}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), stored);

        let fresh = keyed_frame(7, (2, 6), payload, &auth);
        let reply =
            read_verified_reply(&mut fresh.as_slice(), Some(&key), Some(&reloaded)).unwrap();
        let fresh_nonce = reply.nonce.ok_or("missing keyed nonce").unwrap();
        assert!(fresh_nonce > nonce);
        reloaded.accept(fresh_nonce).unwrap();
        assert_eq!(
            PersistentWatermark::load(&path, &key).unwrap().last(),
            Some(fresh_nonce)
        );

        assert!(read_verified_reply(&mut fresh.as_slice(), Some(&key), None).is_err());
        let legacy = legacy_frame(7, (2, 6), payload);
        let reply = read_verified_reply(&mut legacy.as_slice(), None, None).unwrap();
        assert_eq!(reply.nonce, None);
        cleanup_watermark(&path);
    }
}

#[cfg(all(test, feature = "remote-sessions"))]
mod scoped_checkpoint_tests {
    use super::*;
    use voxy_scene::SCOPED_AUTHENTICATED_CHECKPOINT_HEADER;

    fn key() -> ReplicationKey {
        ReplicationKey::from_bytes([0x7a; 32])
    }

    fn legacy_frame(tick: u64, applied: (u64, u64), payload: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, tick, applied, payload, None, MAX_SNAPSHOT_BYTES).unwrap();
        bytes
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table-driven test covers scoped checkpoint framing, scope/tamper and legacy exclusion"
    )]
    fn scoped_checkpoint_records_roundtrip_and_reject_scope_tamper_and_legacy() {
        let key = key();
        let other = ReplicationKey::from_bytes([0x7b; 32]);
        let auth = Auth::new(key.clone());
        let payload = b"slot-payload-bytes";
        let mut frame = Vec::new();
        write_scoped_frame(
            &mut frame,
            7,
            (2, 6),
            payload,
            42,
            9,
            Some(&auth),
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();
        assert!(frame.starts_with(&SCOPED_AUTHENTICATED_CHECKPOINT_HEADER));
        let (epoch, record) = read_scoped_record(
            &mut frame.as_slice(),
            AuthenticatedRecordKind::ScopedCheckpoint,
            42,
            &key,
            frame.len(),
        )
        .unwrap();
        assert_eq!(epoch, 9);
        assert_eq!(record.prefix.len(), 40);
        let (session, record_epoch, family) = scoped_record_scope(&record.prefix).unwrap();
        assert_eq!((session, record_epoch), (42, 9));
        assert_eq!(authenticated_prefix_u64(family, 0).unwrap(), 7);
        assert_eq!(authenticated_prefix_u64(family, 8).unwrap(), 2);
        assert_eq!(authenticated_prefix_u64(family, 16).unwrap(), 6);
        assert_eq!(record.payload, payload);
        let mut watermark = NonceWatermark::new();
        watermark
            .accept_record(&key, AuthenticatedRecordKind::ScopedCheckpoint, &record)
            .unwrap();
        assert!(
            watermark
                .accept_record(&key, AuthenticatedRecordKind::ScopedCheckpoint, &record)
                .unwrap_err()
                .to_string()
                .contains("replay")
        );
        for (offset, label) in [
            (0, "header"),
            (5, "session"),
            (13, "epoch"),
            (21, "tick"),
            (29, "sequence"),
            (37, "applied"),
            (45, "nonce"),
            (53, "tag"),
            (89, "payload"),
        ] {
            let mut tampered = frame.clone();
            tampered[offset] ^= 0x40;
            assert!(
                read_scoped_record(
                    &mut tampered.as_slice(),
                    AuthenticatedRecordKind::ScopedCheckpoint,
                    42,
                    &key,
                    tampered.len(),
                )
                .is_err(),
                "{label} tamper accepted"
            );
        }
        assert!(
            read_scoped_record(
                &mut frame.as_slice(),
                AuthenticatedRecordKind::ScopedCheckpoint,
                42,
                &other,
                frame.len(),
            )
            .is_err()
        );

        let mut unkeyed = Vec::new();
        write_scoped_frame(
            &mut unkeyed,
            7,
            (2, 6),
            payload,
            42,
            9,
            None,
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();
        assert!(unkeyed.starts_with(&SCOPED_CHECKPOINT_REPLY_HEADER));
        assert_eq!(unkeyed.len(), 5 + 16 + 24 + 4 + payload.len());
        assert_eq!(&unkeyed[5..13], &42u64.to_be_bytes());
        assert_eq!(&unkeyed[13..21], &9u64.to_be_bytes());
        assert_eq!(&unkeyed[21..29], &7u64.to_be_bytes());
        assert_eq!(&unkeyed[29..37], &2u64.to_be_bytes());
        assert_eq!(&unkeyed[37..45], &6u64.to_be_bytes());
        assert_eq!(&unkeyed[45..49], &(payload.len() as u32).to_be_bytes());
        assert_eq!(&unkeyed[49..], payload);

        // Legacy and scoped frames are mutually exclusive.
        let legacy = legacy_frame(7, (2, 6), payload);
        assert!(
            read_scoped_record(
                &mut legacy.as_slice(),
                AuthenticatedRecordKind::ScopedCheckpoint,
                42,
                &key,
                legacy.len(),
            )
            .is_err()
        );
        let mut legacy_keyed = Vec::new();
        write_authenticated_record(
            &mut legacy_keyed,
            AuthenticatedRecordKind::Checkpoint,
            &prefix(7, (2, 6)),
            1,
            payload,
            &key,
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();
        assert!(
            read_scoped_record(
                &mut legacy_keyed.as_slice(),
                AuthenticatedRecordKind::ScopedCheckpoint,
                42,
                &key,
                legacy_keyed.len(),
            )
            .is_err()
        );
        assert!(
            read_authenticated_record(
                &mut frame.as_slice(),
                AuthenticatedRecordKind::Checkpoint,
                frame.len(),
            )
            .is_err()
        );
    }

    fn temp_scoped_dir(name: &str) -> std::path::PathBuf {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voxy-checkpoint-scoped-{}-{unique}-{name}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers keyed/unkeyed scoped checkpoint rejection, stale epoch and slot non-creation"
    )]
    fn scoped_checkpoint_receive_rejects_wrong_session_stale_epoch_tamper_and_legacy() {
        let key = key();
        let auth = Auth::new(key.clone());
        let dir = temp_scoped_dir("keyed");
        let slot = dir.join("slot.save");
        let watermark_path = dir.join("auth.watermark");
        let mut watermark = PersistentWatermark::load(&watermark_path, &key).unwrap();
        let mut epoch_state = crate::remote::ClientEpoch::load(&dir, Some(&key)).unwrap();
        let mut frame = Vec::new();
        write_scoped_frame(
            &mut frame,
            7,
            (2, 6),
            b"slot-payload",
            42,
            9,
            Some(&auth),
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();

        let error = receive_scoped(
            &mut frame.as_slice(),
            &slot,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
            43,
        )
        .unwrap_err();
        assert!(error.to_string().contains("session mismatch"), "{error}");
        assert!(!slot.exists());

        let mut tampered = frame.clone();
        tampered[53] ^= 0x40;
        assert!(
            receive_scoped(
                &mut tampered.as_slice(),
                &slot,
                Some(&key),
                Some(&mut watermark),
                &mut epoch_state,
                42,
            )
            .is_err()
        );
        assert!(!slot.exists());

        epoch_state.accept(10).unwrap();
        let error = receive_scoped(
            &mut frame.as_slice(),
            &slot,
            Some(&key),
            Some(&mut watermark),
            &mut epoch_state,
            42,
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("stale server epoch"),
            "unexpected stale error: {error}"
        );
        assert!(!slot.exists());
        let _ = std::fs::remove_dir_all(&dir);

        // Unkeyed wrong-session/stale-epoch replies are rejected before slot decode.
        let plain_dir = temp_scoped_dir("plain");
        let plain_slot = plain_dir.join("slot.save");
        let mut plain_epoch = crate::remote::ClientEpoch::load(&plain_dir, None).unwrap();
        plain_epoch.accept(10).unwrap();
        let mut unkeyed = Vec::new();
        write_scoped_frame(
            &mut unkeyed,
            7,
            (2, 6),
            b"slot-payload",
            42,
            9,
            None,
            MAX_SNAPSHOT_BYTES,
        )
        .unwrap();
        let error = receive_scoped(
            &mut unkeyed.as_slice(),
            &plain_slot,
            None,
            None,
            &mut plain_epoch,
            43,
        )
        .unwrap_err();
        assert!(error.to_string().contains("session mismatch"), "{error}");
        let error = receive_scoped(
            &mut unkeyed.as_slice(),
            &plain_slot,
            None,
            None,
            &mut plain_epoch,
            42,
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("stale server epoch"),
            "unexpected unkeyed stale error: {error}"
        );
        assert!(!plain_slot.exists());
        let _ = std::fs::remove_dir_all(&plain_dir);
    }
}
