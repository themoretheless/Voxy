//! Capture a portable game at a fixed-step boundary, only on demand. Multiple
//! requests pending at that boundary share one immutable serialized checkpoint.
use super::{Auth, HeadlessGame, MAX_CONCURRENT_REQUESTS, MAX_SNAPSHOT_BYTES, Result};
use std::io::Write;
use std::sync::{Arc, mpsc};
use std::time::Duration;
use voxy_scene::{
    AuthenticatedRecordKind, NonceWatermark, PersistentWatermark, ReplicationKey,
    authenticated_prefix_u64, read_authenticated_record, write_authenticated_record,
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

pub(super) fn write_reply(
    writer: &mut impl Write,
    inbox: &mpsc::SyncSender<Request>,
    auth: Option<&Auth>,
) -> Result<()> {
    let (tx, rx) = mpsc::sync_channel(1);
    inbox
        .try_send(Request(tx))
        .map_err(|_| "checkpoint service busy")?;
    let image = rx.recv_timeout(Duration::from_secs(3))??;
    write_frame(
        writer,
        image.tick,
        image.applied,
        &image.bytes,
        auth,
        MAX_SNAPSHOT_BYTES,
    )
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
