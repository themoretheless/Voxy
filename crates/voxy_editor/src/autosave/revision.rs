//! Cooperating editor windows and MCP sessions share a single scene sidecar.
//! Acquire a stable lock before comparing bytes. Locking the journal itself
//! would protect the wrong inode after the first atomic rename.

use super::{AutosaveJournal, autosave_path_for};
use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub(crate) struct JournalRevision(Option<blake3::Hash>);

pub(crate) struct JournalGuard {
    _lock: File,
    path: PathBuf,
}

fn require_regular_or_missing(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(()),
        Ok(_) => Err(format!("expected a regular file at {}", path.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("inspect {}: {error}", path.display())),
    }
}

fn read(path: &Path, limit: usize) -> Result<Option<Vec<u8>>, String> {
    require_regular_or_missing(path)?;
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("open autosave {}: {error}", path.display())),
    };
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("read autosave {}: {error}", path.display()))?;
    if bytes.len() > limit {
        return Err(format!(
            "autosave exceeds {limit} bytes, move {} aside before editing",
            path.display()
        ));
    }
    Ok(Some(bytes))
}

pub(crate) fn lock_authoring_file(scene: &Path) -> Result<File, String> {
    let parent = scene.parent().ok_or("missing scene parent")?;
    let cache = parent.join(".voxy-cache");
    fs::create_dir_all(&cache).map_err(|e| format!("open {}: {e}", cache.display()))?;
    if !fs::symlink_metadata(&cache)
        .map_err(|e| e.to_string())?
        .is_dir()
    {
        return Err(format!(
            "expected a project cache directory at {}",
            cache.display()
        ));
    }
    let name = scene.file_name().ok_or("missing file name")?;
    let key = blake3::hash(name.as_encoded_bytes()).to_hex();
    let path = cache.join(format!("authoring-{key}.lock"));
    require_regular_or_missing(&path)?;
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|e| format!("open authoring lock for {}: {e}", scene.display()))?;
    lock.try_lock()
        .map_err(|e| format!("file busy {}: {e}", scene.display()))?;
    Ok(lock)
}

impl JournalRevision {
    pub fn observed(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn observe(&mut self, path: &Path, limit: usize) -> Result<Option<Vec<u8>>, String> {
        self.0 = None;
        let bytes = read(path, limit)?;
        self.0 = bytes.as_deref().map(blake3::hash);
        Ok(bytes)
    }

    pub fn lock(&self, scene: &Path) -> Result<JournalGuard, String> {
        let path = autosave_path_for(scene);
        let lock = lock_authoring_file(scene)?;
        let current = read(&path, crate::scene_limits::DOCUMENT_BYTES)?;
        if self.0 != current.as_deref().map(blake3::hash) {
            return Err(format!(
                "autosave changed in another session, preserve {} before retrying",
                path.display()
            ));
        }
        Ok(JournalGuard { _lock: lock, path })
    }

    pub fn remove_observed(&mut self, scene: &Path) -> Result<(), String> {
        if self.observed() {
            self.lock(scene)?.remove(self)?;
        }
        Ok(())
    }

    pub fn write(
        &mut self,
        scene: &Path,
        journal: &AutosaveJournal,
        limit: usize,
    ) -> Result<PathBuf, String> {
        let bytes =
            serde_json::to_vec_pretty(journal).map_err(|e| format!("encode autosave: {e}"))?;
        let guard = self.lock(scene)?;
        let save = if self.observed() {
            voxy_assets::save_atomic_file
        } else {
            voxy_assets::save_atomic_new_file
        };
        save(&guard.path, &bytes, limit)
            .map_err(|e| format!("write autosave {}: {e}", guard.path.display()))?;
        self.0 = Some(blake3::hash(&bytes));
        Ok(guard.path)
    }
}

impl JournalGuard {
    pub fn remove(&self, revision: &mut JournalRevision) -> Result<(), String> {
        if revision.observed() {
            fs::remove_file(&self.path)
                .map_err(|e| format!("remove autosave {}: {e}", self.path.display()))?;
            revision.0 = None;
        }
        Ok(())
    }
}
