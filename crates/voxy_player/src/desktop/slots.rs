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

/// Installed games may start in a read-only or shared directory. Scope slots by
/// validated package contents so moving the application preserves the saves,
/// and unrelated games (including ones with the same title) cannot overwrite them.
/// # Errors
/// A user data directory must be available and every package entry must
/// have a valid fingerprint within the desktop archive budget.
pub fn bundled_slot_root(package: &voxy_assets::ResourcePackage) -> Result<PathBuf, String> {
    let data = installed_games_dir().ok_or("user data folder unavailable, specify --slot-dir")?;
    bundled_slot_root_at(&data, package)
}

/// Resolve the same package identity under a host-provided private directory.
///
/// # Errors
/// The root must be absolute and all package entries must be fingerprintable.
pub fn bundled_slot_root_at(
    data: &Path,
    package: &voxy_assets::ResourcePackage,
) -> Result<PathBuf, String> {
    if !data.is_absolute() {
        return Err("installed data directory must be absolute".into());
    }
    let mut key = blake3::Hasher::new();
    for path in package.paths() {
        let id = voxy_assets::AssetId(path.to_owned());
        let digest =
            package.fingerprint(&id, voxy_assets::PROJECT_PACKAGE_LIMITS.max_payload_bytes)?;
        key.update(&(path.len() as u64).to_le_bytes());
        key.update(path.as_bytes());
        key.update(&digest);
    }
    Ok(data.join(key.finalize().to_hex().as_str()).join("saves"))
}

/// Top-level location shared by the native save picker and installed games.
#[must_use]
pub fn installed_games_dir() -> Option<PathBuf> {
    let absolute = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    #[cfg(target_os = "macos")]
    let data = absolute("HOME").map(|p| p.join("Library/Application Support"));
    #[cfg(target_os = "windows")]
    let data = absolute("LOCALAPPDATA");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let data =
        absolute("XDG_DATA_HOME").or_else(|| absolute("HOME").map(|p| p.join(".local/share")));
    data.map(|dir| dir.join("Voxy"))
}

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
    #[must_use]
    pub fn screenshot_path(&self, frame: u64) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        self.root
            .join("screenshots")
            .join(format!("voxy-{stamp}-{frame}.png"))
    }

    /// # Errors
    /// Rejects zero budgets or a byte limit that leaves no space for an envelope.
    pub fn new(root: PathBuf, max_slots: usize, max_slot_bytes: usize) -> Result<Self, String> {
        if max_slots == 0
            || max_slot_bytes == 0
            || max_slot_bytes
                .checked_add(HEADER_BYTES + MAX_META_BYTES)
                .is_none()
        {
            return Err("invalid save-slot budgets".into());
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
        let _guard = self.lock_writer()?;
        let (count, replacing) = self.occupancy(name)?;
        if !replacing && count >= self.max_slots {
            return Err("save-slot capacity exceeded".into());
        }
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
            let migrated = migrate(version, payload)?;
            if migrated.len() > self.max_slot_bytes {
                return Err("migrated save-slot payload exceeds the configured limit".into());
            }
            Ok(migrated)
        }
    }

    /// Lists valid slots sorted by name. Corrupt entries are reported instead of
    /// being silently hidden, so a damaged save cannot look like a missing one.
    /// # Errors
    /// Rejects unreadable directories, malformed headers and IO failures.
    pub fn list(&self) -> Result<Vec<SlotInfo>, String> {
        if !self.root.try_exists().map_err(|e| e.to_string())? {
            return Ok(Vec::new());
        }
        let mut slots = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        for entry in std::fs::read_dir(&self.root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if !slot_path(&path) {
                continue;
            }
            if path.extension().and_then(|ext| ext.to_str()) != Some(EXTENSION) {
                return Err("noncanonical save-slot extension".into());
            }
            if slots.len() >= self.max_slots {
                return Err("save-slot capacity exceeded".into());
            }
            let (info, _, _) = self.read_entry(&path)?;
            if !names.insert(info.name.to_ascii_lowercase()) {
                return Err("duplicate save-slot name differing only by case".into());
            }
            slots.push(info);
        }
        slots.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(slots)
    }

    /// Deletes a slot; returns whether a file existed.
    /// # Errors
    /// Rejects invalid names and IO failures.
    pub fn delete(&self, name: &str) -> Result<bool, String> {
        validate_name(name)?;
        if !self.root.try_exists().map_err(|e| e.to_string())? {
            return Ok(false);
        }
        let _guard = self.lock_writer()?;
        let (_, exists) = self.occupancy(name)?;
        if !exists {
            return Ok(false);
        }
        let path = self.path(name);
        match std::fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error.to_string()),
        }
    }

    // Separate running game instances can share a save directory. Keep the
    // lock file in place across updates. Removing it after unlock could split
    // contenders between two different file identities.
    fn lock_writer(&self) -> Result<std::fs::File, String> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join(".voxy-slots.lock"))
            .map_err(|e| e.to_string())?;
        voxy_assets::try_lock_exclusive(&file)
            .map_err(|e| format!("cannot lock save directory: {e}"))?;
        Ok(file)
    }

    // Count occupied entries without reading every other save into RAM. A
    // damaged slot still consumes a place and can be overwritten by its owner.
    fn occupancy(&self, name: &str) -> Result<(usize, bool), String> {
        let expected = format!("{name}.{EXTENSION}");
        let mut count = 0;
        let mut exists = false;
        for entry in std::fs::read_dir(&self.root).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if !slot_path(&path) {
                continue;
            }
            let file = path.file_name().and_then(|s| s.to_str());
            if file == Some(expected.as_str()) {
                exists = true;
            } else if file.is_some_and(|other| other.eq_ignore_ascii_case(&expected)) {
                return Err("save-slot name differs from an existing slot only by case".into());
            }
            count += 1;
        }
        Ok((count, exists))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.{EXTENSION}"))
    }

    fn read_versioned(&self, name: &str) -> Result<(u32, Vec<u8>), String> {
        validate_name(name)?;
        let (_, version, bytes) = self.read_entry(&self.path(name))?;
        Ok((version, bytes))
    }

    fn read_entry(&self, path: &Path) -> Result<(SlotInfo, u32, Vec<u8>), String> {
        let bytes = read_bounded(path, self.max_slot_bytes)?;
        let (info, version, payload) = unpack(bytes, self.max_slot_bytes)?;
        if path.file_stem().and_then(|s| s.to_str()) != Some(info.name.as_str()) {
            return Err("save-slot name does not match its file".into());
        }
        Ok((info, version, payload))
    }
}

/// Accept both a raw game checkpoint and a named F5 save copied from the
/// player's data directory. The caller must still admit the game payload
/// against its project and runtime configuration.
/// # Errors
/// Rejects oversized files, malformed envelopes, unsupported versions and I/O.
pub fn read_game_file(path: &Path) -> Result<Vec<u8>, String> {
    let limit = super::save::LIMIT;
    let bytes = read_bounded(path, limit)?;
    if bytes.starts_with(MAGIC) {
        let (_, version, payload) = unpack(bytes, limit)?;
        if version != VERSION {
            return Err(format!("unsupported save-slot version {version}"));
        }
        Ok(payload)
    } else if bytes.len() <= limit && bytes.starts_with(super::save::MAGIC) {
        Ok(bytes)
    } else {
        Err("invalid or oversized player save file".into())
    }
}

fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let max = limit
        .checked_add(HEADER_BYTES + MAX_META_BYTES)
        .ok_or("invalid save-slot budget")?;
    // Opening a FIFO for reading can block before File::metadata is available.
    if !path.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("expected a regular player save file".into());
    }
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > max as u64 {
        return Err("save-slot file exceeds the configured limit or is not a file".into());
    }
    file.take((max as u64).saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > max {
        return Err("save-slot file grew past the configured limit".into());
    }
    Ok(bytes)
}

// Metadata, version and payload must all come from the same open file. The
// game can atomically replace a quick save while another host is reading it.
fn unpack(mut bytes: Vec<u8>, limit: usize) -> Result<(SlotInfo, u32, Vec<u8>), String> {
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
            .map_err(|_| "invalid metadata length")?,
    ) as usize;
    let expected = u64::from_le_bytes(
        bytes[16..24]
            .try_into()
            .map_err(|_| "invalid payload length")?,
    );
    if meta_len > MAX_META_BYTES || expected > limit as u64 {
        return Err("save-slot budget exceeded".into());
    }
    let start = HEADER_BYTES + meta_len;
    let metadata: Metadata = serde_json::from_slice(
        bytes
            .get(HEADER_BYTES..start)
            .ok_or("truncated save-slot metadata")?,
    )
    .map_err(|e| e.to_string())?;
    // A copied save can have a legacy device stem inside the envelope.
    // Its metadata is never interpreted as a filesystem path.
    validate_metadata_name(&metadata.name)?;
    let payload = &bytes[start..];
    if metadata.payload_bytes != expected
        || payload.len() as u64 != expected
        || bytes[24..56] != *blake3::hash(payload).as_bytes()
    {
        return Err("save-slot checksum or length mismatch".into());
    }
    let info = SlotInfo {
        name: metadata.name,
        saved_at_unix_ms: metadata.saved_at_unix_ms,
        payload_bytes: expected,
    };
    bytes.drain(..start);
    Ok((info, version, bytes))
}

fn slot_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION))
}

/// Same portable file stem for the command line and the named store.
/// # Errors
/// Rejects blank, long, non-ASCII, path-like and reserved device names.
pub fn validate_name(name: &str) -> Result<(), String> {
    validate_metadata_name(name)?;
    let stem = name.to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "AUX" | "NUL" | "PRN")
        || matches!(
            stem.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
    {
        return Err("save-slot name is a reserved device name".into());
    }
    Ok(())
}

fn validate_metadata_name(name: &str) -> Result<(), String> {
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
    fn independent_writers_share_capacity_and_release_the_lock_after_failure() {
        let a = store(2, 8);
        let b = SlotStore::new(a.root.clone(), 2, 8).unwrap();
        a.write("one", b"1").unwrap();
        let guard = a.lock_writer().unwrap();
        assert!(b.write("two", b"2").is_err());
        assert!(b.delete("one").is_err());
        assert_eq!(b.read("one").unwrap(), b"1");
        drop(guard);
        assert!(b.write("ONE", b"2").is_err());
        std::fs::write(a.path("one"), b"corrupt").unwrap();
        b.write("two", b"2").unwrap();
        assert!(a.write("three", b"3").is_err());
        assert!(b.list().is_err());
        a.write("one", b"fixed").unwrap();
        assert_eq!(b.list().unwrap().len(), 2);
        assert!(read_game_file(&a.root).is_err());
        std::fs::remove_dir_all(a.root).unwrap();
    }

    #[test]
    fn direct_open_reads_copied_quick_save_and_preserves_raw_checkpoints() {
        let store = store(2, 128);
        let data = b"VOXYSAV1test";
        store.write("quick", data).unwrap();
        let path = store.path("quick");
        assert_eq!(read_game_file(&path).unwrap(), data);
        let copy = store.root.join("saved copy.voxyslot");
        std::fs::copy(&path, &copy).unwrap();
        assert_eq!(read_game_file(&copy).unwrap(), data);
        assert!(store.list().is_err());
        std::fs::write(&copy, data).unwrap();
        assert_eq!(read_game_file(&copy).unwrap(), data);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[8..12].copy_from_slice(&77_u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();
        assert!(read_game_file(&path).is_err());
        std::fs::remove_dir_all(store.root).unwrap();
    }

    #[test]
    fn oversized_or_misnamed_slot_never_enters_the_named_store() {
        let large = store(2, 16);
        large.write("quick", b"123456789").unwrap();
        let small = SlotStore::new(large.root.clone(), 2, 8).unwrap();
        assert!(small.read("quick").is_err());
        assert!(small.list().is_err());
        let path = large.path("quick");
        let moved = large.path("other");
        std::fs::rename(&path, &moved).unwrap();
        assert!(large.read("other").is_err());
        assert!(large.list().is_err());
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(32 * 1024 * 1024).unwrap();
        assert!(large.read("quick").is_err());
        assert!(SlotStore::new(large.root.clone(), 1, usize::MAX).is_err());
        std::fs::remove_dir_all(large.root).unwrap();
    }

    #[test]
    fn copied_legacy_save_can_recover_a_device_name_without_creating_one() {
        let store = store(1, 64);
        store.write("old", b"data").unwrap();
        let path = store.path("old");
        let mut bytes = std::fs::read(&path).unwrap();
        let index = bytes
            .windows(5)
            .position(|bytes| bytes == br#""old""#)
            .unwrap();
        bytes[index + 1..index + 4].copy_from_slice(b"con");
        std::fs::write(&path, bytes).unwrap();
        assert!(store.write("CON", b"new").is_err());
        assert!(store.read("old").is_err());
        assert_eq!(read_game_file(&path).unwrap(), b"data");
        std::fs::remove_dir_all(store.root).unwrap();
    }

    #[test]
    fn aliases_cannot_remove_or_replace_a_save_across_platforms() {
        let store = store(1, 64);
        store.write("Quick", b"first").unwrap();
        assert!(store.delete("QUICK").is_err());
        assert!(store.write("quick", b"other").is_err());
        assert_eq!(store.read("Quick").unwrap(), b"first");
        let path = store.path("Quick");
        let renamed = store.root.join("Quick.VOXYSLOT");
        std::fs::rename(&path, &renamed).unwrap();
        assert!(store.delete("Quick").is_err());
        assert!(store.write("Quick", b"other").is_err());
        assert!(store.write("new", b"other").is_err());
        assert!(store.list().is_err());
        assert_eq!(read_game_file(&renamed).unwrap(), b"first");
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
        assert!(store.list().is_err());
        assert!(read_game_file(&path).is_err());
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
        assert!(
            store
                .read_with_migration("legacy", |_, _| Ok(vec![0; 65]))
                .is_err()
        );
        std::fs::remove_dir_all(store.root).unwrap();
    }
}
