//! Bounded named save slots layered over the existing player checkpoint bytes.
//!
//! The store owns file layout, metadata, checksums and slot budgets. It does not
//! interpret the checkpoint payload; migration is an explicit caller callback.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"VOXYSLOT";
const VERSION: u32 = 1;
const HEADER_BYTES: usize = MAGIC.len() + 4 + 4 + 8 + blake3::OUT_LEN;
const MAX_META_BYTES: usize = 4096;
const EXTENSION: &str = "voxyslot";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotInfo {
    pub name: String,
    pub saved_at_unix_ms: u64,
    pub payload_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct SlotStore {
    root: PathBuf,
    max_slots: usize,
    max_slot_bytes: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    name: String,
    saved_at_unix_ms: u64,
    payload_bytes: u64,
}

impl SlotStore {
    /// # Errors
    /// Rejects zero budgets.
    pub fn new(root: PathBuf, max_slots: usize, max_slot_bytes: usize) -> Result<Self, String> {
        if max_slots == 0 || max_slot_bytes == 0 {
            return Err("save-slot budgets must be positive".into());
        }
        Ok(Self {
            root,
            max_slots,
            max_slot_bytes,
        })
    }

    /// Writes one slot atomically. Replacing an existing slot is allowed and
    /// does not consume an additional slot.
    /// # Errors
    /// Rejects invalid names, oversized payloads, slot-count exhaustion and IO.
    pub fn write(&self, name: &str, payload: &[u8]) -> Result<SlotInfo, String> {
        validate_name(name)?;
        if payload.len() > self.max_slot_bytes {
            return Err("save-slot payload exceeds the configured limit".into());
        }
        std::fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let path = self.path(name);
        let replacing = path.is_file();
        if !replacing && self.list()?.len() >= self.max_slots {
            return Err("save-slot capacity exceeded".into());
        }
        let saved_at_unix_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_millis()
            .try_into()
            .map_err(|_| "save-slot timestamp overflow".to_owned())?;
        let metadata = Metadata {
            name: name.to_owned(),
            saved_at_unix_ms,
            payload_bytes: u64::try_from(payload.len()).map_err(|e| e.to_string())?,
        };
        let metadata = serde_json::to_vec(&metadata).map_err(|e| e.to_string())?;
        if metadata.len() > MAX_META_BYTES {
            return Err("save-slot metadata is too large".into());
        }
        let mut bytes = Vec::with_capacity(HEADER_BYTES + metadata.len() + payload.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(
            &u32::try_from(metadata.len())
                .map_err(|_| "save-slot metadata length overflow".to_owned())?
                .to_le_bytes(),
        );
        bytes.extend_from_slice(
            &u64::try_from(payload.len())
                .map_err(|_| "save-slot payload length overflow".to_owned())?
                .to_le_bytes(),
        );
        bytes.extend_from_slice(blake3::hash(payload).as_bytes());
        bytes.extend_from_slice(&metadata);
        bytes.extend_from_slice(payload);
        voxy_assets::save_atomic_file(
            &path,
            &bytes,
            HEADER_BYTES + MAX_META_BYTES + self.max_slot_bytes,
        )
        .map_err(|e| e.to_string())?;
        Ok(SlotInfo {
            name: name.to_owned(),
            saved_at_unix_ms,
            payload_bytes: u64::try_from(payload.len()).map_err(|e| e.to_string())?,
        })
    }

    /// Reads and validates one current-version slot.
    /// # Errors
    /// Rejects invalid names, missing/corrupt files, version mismatches and IO.
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        self.read_with_migration(name, |version, _| {
            Err(format!("unsupported save-slot version {version}"))
        })
    }

    /// Reads any stored version and lets the caller migrate its payload.
    /// The header checksum is verified before the callback runs.
    /// # Errors
    /// Rejects invalid names, missing/corrupt files and migration failure.
    pub fn read_with_migration(
        &self,
        name: &str,
        migrate: impl FnOnce(u32, Vec<u8>) -> Result<Vec<u8>, String>,
    ) -> Result<Vec<u8>, String> {
        let (version, payload) = self.read_versioned(name)?;
        if version == VERSION {
            Ok(payload)
        } else {
            migrate(version, payload)
        }
    }

    /// Lists valid slots sorted by name. Corrupt entries are reported instead of
    /// being silently hidden, so a damaged save cannot look like a missing one.
    /// # Errors
    /// Rejects unreadable directories, malformed headers and IO failures.
    pub fn list(&self) -> Result<Vec<SlotInfo>, String> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let mut slots = Vec::new();
        for entry in std::fs::read_dir(&self.root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some(EXTENSION) {
                continue;
            }
            let (info, _) = self.read_header(&path)?;
            slots.push(info);
        }
        slots.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(slots)
    }

    /// Deletes a slot; returns whether a file existed.
    /// # Errors
    /// Rejects invalid names and IO failures.
    #[allow(dead_code, reason = "exposed for a future slot-management UI")]
    pub fn delete(&self, name: &str) -> Result<bool, String> {
        validate_name(name)?;
        let path = self.path(name);
        match std::fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.to_string()),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.{EXTENSION}"))
    }

    fn read_versioned(&self, name: &str) -> Result<(u32, Vec<u8>), String> {
        validate_name(name)?;
        let path = self.path(name);
        let (_, version) = self.read_header(&path)?;
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        if bytes.len() < HEADER_BYTES {
            return Err("truncated save-slot header".into());
        }
        let meta_len = u32::from_le_bytes(
            bytes[12..16]
                .try_into()
                .map_err(|_| "invalid save-slot metadata length")?,
        ) as usize;
        if meta_len > MAX_META_BYTES {
            return Err("invalid save-slot metadata length".into());
        }
        let payload_start = HEADER_BYTES
            .checked_add(meta_len)
            .ok_or("save-slot length overflow")?;
        let payload = bytes
            .get(payload_start..)
            .ok_or("truncated save-slot payload")?;
        let expected = u64::from_le_bytes(
            bytes[16..24]
                .try_into()
                .map_err(|_| "invalid save-slot payload length")?,
        );
        if payload.len() as u64 != expected || bytes[24..56] != *blake3::hash(payload).as_bytes() {
            return Err("save-slot checksum or length mismatch".into());
        }
        Ok((version, payload.to_vec()))
    }

    fn read_header(&self, path: &Path) -> Result<(SlotInfo, u32), String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        if bytes.len() < HEADER_BYTES || &bytes[..8] != MAGIC {
            return Err("invalid save-slot header".into());
        }
        let version = u32::from_le_bytes(
            bytes[8..12]
                .try_into()
                .map_err(|_| "invalid save-slot version")?,
        );
        let meta_len = u32::from_le_bytes(
            bytes[12..16]
                .try_into()
                .map_err(|_| "invalid save-slot metadata length")?,
        ) as usize;
        if meta_len > MAX_META_BYTES {
            return Err("save-slot metadata is too large".into());
        }
        let meta_end = HEADER_BYTES
            .checked_add(meta_len)
            .ok_or("save-slot length overflow")?;
        let metadata: Metadata = serde_json::from_slice(
            bytes
                .get(HEADER_BYTES..meta_end)
                .ok_or("truncated save-slot metadata")?,
        )
        .map_err(|e| e.to_string())?;
        if metadata.payload_bytes
            != u64::from_le_bytes(
                bytes[16..24]
                    .try_into()
                    .map_err(|_| "invalid save-slot payload length")?,
            )
        {
            return Err("save-slot metadata payload length mismatch".into());
        }
        Ok((
            SlotInfo {
                name: metadata.name,
                saved_at_unix_ms: metadata.saved_at_unix_ms,
                payload_bytes: metadata.payload_bytes,
            },
            version,
        ))
    }
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 64
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err("save-slot name must be 1..=64 ASCII letters, digits, '-' or '_'".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(max_slots: usize, max_slot_bytes: usize) -> SlotStore {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("voxy-slots-{}-{serial}", std::process::id()));
        SlotStore::new(root, max_slots, max_slot_bytes).unwrap()
    }

    #[test]
    fn round_trips_lists_and_deletes_named_slots() {
        let store = store(2, 1024);
        let info = store.write("slot-1", b"checkpoint-bytes").unwrap();
        assert_eq!(info.name, "slot-1");
        assert_eq!(info.payload_bytes, 16);
        assert_eq!(store.read("slot-1").unwrap(), b"checkpoint-bytes");
        assert_eq!(store.list().unwrap().len(), 1);
        store.write("slot-1", b"replacement").unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        assert_eq!(store.read("slot-1").unwrap(), b"replacement");
        assert!(store.delete("slot-1").unwrap());
        assert!(!store.delete("slot-1").unwrap());
        std::fs::remove_dir_all(store.root).unwrap();
    }

    #[test]
    fn rejects_traversal_capacity_and_oversized_payloads() {
        let store = store(1, 8);
        assert!(store.write("../escape", b"x").is_err());
        assert!(store.write("", b"x").is_err());
        assert!(store.write("bad name", b"x").is_err());
        assert!(store.write("too-big", b"123456789").is_err());
        store.write("first", b"1").unwrap();
        assert!(store.write("second", b"2").is_err());
        std::fs::remove_dir_all(store.root).unwrap();
    }

    #[test]
    fn corrupt_and_truncated_files_are_rejected() {
        let store = store(1, 64);
        store.write("slot", b"payload").unwrap();
        let path = store.root.join(format!("slot.{EXTENSION}"));
        let original = std::fs::read(&path).unwrap();
        let mut corrupt = original.clone();
        let last = corrupt.len() - 1;
        corrupt[last] ^= 0xff;
        std::fs::write(&path, &corrupt).unwrap();
        assert!(store.read("slot").is_err());
        std::fs::write(&path, &original[..HEADER_BYTES]).unwrap();
        assert!(store.read("slot").is_err());
        std::fs::remove_dir_all(store.root).unwrap();
    }

    #[test]
    fn migration_receives_the_stored_version_and_payload() {
        let store = store(1, 64);
        store.write("legacy", b"old-payload").unwrap();
        let path = store.root.join(format!("legacy.{EXTENSION}"));
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&0_u32.to_le_bytes());
        std::fs::write(&path, &bytes).unwrap();
        let migrated = store
            .read_with_migration("legacy", |version, payload| {
                assert_eq!(version, 0);
                assert_eq!(payload, b"old-payload");
                Ok(b"new-payload".to_vec())
            })
            .unwrap();
        assert_eq!(migrated, b"new-payload");
        std::fs::remove_dir_all(store.root).unwrap();
    }
}
