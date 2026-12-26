//! Root-scoped file input provider for trusted project directories and zero-extract packages.
use crate::{AssetId, ResourcePackage};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

/// Cheap source identity used by caches that want to avoid re-reading and
/// hashing unchanged files every frame.
///
/// Directory sources use file length and filesystem modification time; package
/// sources use the precomputed, validated payload digest. Callers that need
/// content certainty beyond normal edit semantics should compare the full
/// [`AssetSourceProvider::fingerprint`] after this stamp changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceStamp {
    /// Source byte length.
    pub len: u64,
    /// Filesystem modification time for directory sources, when available.
    pub modified: Option<SystemTime>,
    /// Precomputed digest for in-memory package sources.
    pub digest: Option<[u8; 32]>,
}

/// Unified source byte/fingerprint provider supporting both root-scoped project
/// directories (`FileInputs`) and zero-extract in-memory `.vpak` archives (`ResourcePackage`).
#[derive(Clone, Debug)]
pub enum AssetSourceProvider {
    Directory(FileInputs),
    Package(Arc<ResourcePackage>),
}

impl From<FileInputs> for AssetSourceProvider {
    fn from(files: FileInputs) -> Self {
        Self::from_files(files)
    }
}

impl AssetSourceProvider {
    #[must_use]
    pub const fn from_files(files: FileInputs) -> Self {
        Self::Directory(files)
    }

    #[must_use]
    pub const fn from_package(package: Arc<ResourcePackage>) -> Self {
        Self::Package(package)
    }

    /// Reads a validated root-relative source within `limit` bytes.
    /// # Errors
    /// Propagates the underlying `FileInputs::read` or `ResourcePackage::read` error.
    pub fn read(&self, id: &AssetId, limit: usize) -> Result<Vec<u8>, String> {
        match self {
            Self::Directory(files) => files.read(id, limit),
            Self::Package(package) => package.read(id, limit),
        }
    }

    /// Reads an optional source. Only a missing entry permits a default.
    /// # Errors
    /// Invalid paths, unreadable sources and exceeded limits fail as in [Self::read].
    pub fn read_optional(&self, id: &AssetId, limit: usize) -> Result<Option<Vec<u8>>, String> {
        match self {
            Self::Directory(files) => files.read_optional(id, limit),
            Self::Package(package) => package.read_optional(id, limit),
        }
    }

    /// Computes or returns the validated BLAKE3 digest of `id` within `limit` bytes.
    /// # Errors
    /// Propagates the underlying `FileInputs::fingerprint` or `ResourcePackage::fingerprint` error.
    pub fn fingerprint(&self, id: &AssetId, limit: usize) -> Result<[u8; 32], String> {
        match self {
            Self::Directory(files) => files.fingerprint(id, limit),
            Self::Package(package) => package.fingerprint(id, limit),
        }
    }

    /// Returns a cheap change-detection stamp without reading source bytes.
    ///
    /// Directory sources stat the validated path (length + mtime); package
    /// sources return their already-verified payload digest. `None` means the
    /// validated directory entry is absent, while errors preserve the path,
    /// symlink, IO and byte-budget checks of [`Self::read`] and
    /// [`Self::fingerprint`].
    /// # Errors
    /// Propagates the underlying `FileInputs::source_stamp` or
    /// `ResourcePackage::fingerprint` error.
    pub fn source_stamp(&self, id: &AssetId, limit: usize) -> Result<Option<SourceStamp>, String> {
        match self {
            Self::Directory(files) => files.source_stamp(id, limit),
            Self::Package(package) => package.fingerprint(id, limit).map(|digest| {
                Some(SourceStamp {
                    len: 0,
                    modified: None,
                    digest: Some(digest),
                })
            }),
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileInputs {
    root: PathBuf,
}
impl FileInputs {
    /// # Errors
    /// Fails if the source root cannot be resolved or is not a directory.
    pub fn new(root: impl AsRef<Path>) -> std::io::Result<Self> {
        let root = root.as_ref().canonicalize()?;
        if !root.is_dir() {
            return Err(std::io::Error::other("source root is not a directory"));
        }
        Ok(Self { root })
    }
    /// Reads a relative path, checking resolved symlinks remain inside the root.
    /// Reads at most limit + one sentinel byte to detect oversized files.
    /// This portable path check assumes a trusted project directory: concurrent
    /// symlink replacement between resolution and opening is not prevented.
    /// # Errors
    /// Rejects non-normal paths, escaping symlinks, non-files, IO and byte limits.
    pub fn read(&self, id: &AssetId, limit: usize) -> Result<Vec<u8>, String> {
        self.read_optional(id, limit)?
            .ok_or_else(|| format!("missing source {}", id.0))
    }
    /// Reads an optional file with the same admission checks as [Self::read].
    /// # Errors
    /// Only a missing directory entry is optional. Broken links and IO errors fail.
    pub fn read_optional(&self, id: &AssetId, limit: usize) -> Result<Option<Vec<u8>>, String> {
        let Some(file) = self.open_bounded(id, limit)? else {
            return Ok(None);
        };
        let read_limit = u64::try_from(limit)
            .map_err(|e| e.to_string())?
            .checked_add(1)
            .ok_or("input limit overflow")?;
        let mut bytes = Vec::new();
        file.take(read_limit)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > limit {
            return Err("input byte limit exceeded".into());
        }
        Ok(Some(bytes))
    }
    /// Hashes all file bytes with a fixed 64 KiB scratch buffer. The byte budget
    /// is enforced both against opened-file metadata and while reading, so a
    /// concurrently growing file cannot bypass admission. Same trusted-root
    /// assumptions as `read` apply; concurrent edits are not an atomic snapshot.
    /// # Errors
    /// Reports the same path, IO and byte-limit errors as `read`.
    pub fn fingerprint(&self, id: &AssetId, limit: usize) -> Result<[u8; 32], String> {
        let file = self
            .open_bounded(id, limit)?
            .ok_or_else(|| format!("missing source {}", id.0))?;
        let read_limit = u64::try_from(limit)
            .map_err(|e| e.to_string())?
            .checked_add(1)
            .ok_or("input limit overflow")?;
        let mut reader = file.take(read_limit);
        let mut scratch = vec![0_u8; 65536];
        let mut remaining = limit;
        let mut hash = blake3::Hasher::new();
        loop {
            let count = match reader.read(&mut scratch) {
                Ok(count) => count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.to_string()),
            };
            if count == 0 {
                return Ok(*hash.finalize().as_bytes());
            }
            remaining = remaining
                .checked_sub(count)
                .ok_or("input byte limit exceeded")?;
            hash.update(&scratch[..count]);
        }
    }
    /// Returns a metadata-only stamp for a validated source (length + mtime)
    /// without reading or hashing its bytes.
    /// # Errors
    /// Reports the same path, symlink, IO and byte-limit errors as [`Self::read`].
    pub fn source_stamp(&self, id: &AssetId, limit: usize) -> Result<Option<SourceStamp>, String> {
        let Some((_, metadata)) = self.resolve_bounded(id, limit)? else {
            return Ok(None);
        };
        Ok(Some(SourceStamp {
            len: metadata.len(),
            modified: metadata.modified().ok(),
            digest: None,
        }))
    }
    fn resolve_bounded(
        &self,
        id: &AssetId,
        limit: usize,
    ) -> Result<Option<(PathBuf, std::fs::Metadata)>, String> {
        let relative = Path::new(&id.0);
        if id.0.is_empty()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("input must be a normal relative path".into());
        }
        let candidate = self.root.join(relative);
        let path = match candidate.canonicalize() {
            Ok(path) => path,
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound
                    && candidate
                        .symlink_metadata()
                        .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
            {
                return Ok(None);
            }
            Err(error) => return Err(error.to_string()),
        };
        if !path.starts_with(&self.root) {
            return Err("input escapes source root".into());
        }
        let metadata = std::fs::metadata(&path).map_err(|e| e.to_string())?;
        if !metadata.is_file() {
            return Err("input is not a file".into());
        }
        if metadata.len() > u64::try_from(limit).map_err(|e| e.to_string())? {
            return Err("input byte limit exceeded".into());
        }
        Ok(Some((path, metadata)))
    }
    fn open_bounded(&self, id: &AssetId, limit: usize) -> Result<Option<File>, String> {
        let Some((path, _)) = self.resolve_bounded(id, limit)? else {
            return Ok(None);
        };
        let file = File::open(path).map_err(|e| e.to_string())?;
        let metadata = file.metadata().map_err(|e| e.to_string())?;
        if !metadata.is_file() {
            return Err("input is not a file".into());
        }
        if metadata.len() > u64::try_from(limit).map_err(|e| e.to_string())? {
            return Err("input byte limit exceeded".into());
        }
        Ok(Some(file))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ImportInputs, InputError};
    #[cfg(unix)]
    #[test]
    fn symlink_resolution_keeps_reads_in_the_source_root() {
        let parent = std::env::temp_dir().join(format!(
            "voxy-input-links-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = parent.join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("inside"), [1]).unwrap();
        std::fs::write(parent.join("outside"), [2]).unwrap();
        std::os::unix::fs::symlink("inside", root.join("local-link")).unwrap();
        std::os::unix::fs::symlink("../outside", root.join("escape-link")).unwrap();
        let provider = FileInputs::new(&root).unwrap();
        std::os::unix::fs::symlink("missing", root.join("broken-link")).unwrap();
        assert_eq!(
            provider
                .read_optional(&AssetId("missing".into()), 1)
                .unwrap(),
            None
        );
        for path in ["broken-link", "escape-link", "../outside"] {
            assert!(provider.read_optional(&AssetId(path.into()), 1).is_err());
        }
        assert_eq!(
            provider.read(&AssetId("local-link".into()), 1).unwrap(),
            vec![1]
        );
        assert_eq!(
            provider.read(&AssetId("escape-link".into()), 1),
            Err("input escapes source root".into())
        );
        std::fs::remove_dir_all(parent).unwrap();
    }

    #[test]
    fn streaming_fingerprint_matches_full_bytes_across_block_boundaries_and_limits() {
        let root = std::env::temp_dir().join(format!(
            "voxy-streaming-input-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let provider = FileInputs::new(&root).unwrap();
        let id = AssetId("source".into());
        for len in [0, 1, 65535, 65536, 65537, 200003] {
            let bytes: Vec<_> = (0..len).map(|i| u8::try_from(i % 251).unwrap()).collect();
            std::fs::write(root.join("source"), &bytes).unwrap();
            assert_eq!(
                provider.fingerprint(&id, len).unwrap(),
                *blake3::hash(&bytes).as_bytes()
            );
            assert_eq!(provider.read(&id, len).unwrap(), bytes);
            if len > 0 {
                assert_eq!(
                    provider.fingerprint(&id, len - 1),
                    Err("input byte limit exceeded".into())
                );
                assert_eq!(
                    provider.read(&id, len - 1),
                    Err("input byte limit exceeded".into())
                );
                let mut changed = bytes;
                changed[len - 1] ^= 1;
                std::fs::write(root.join("source"), &changed).unwrap();
                assert_eq!(
                    provider.fingerprint(&id, len).unwrap(),
                    *blake3::hash(&changed).as_bytes()
                );
            }
        }
        std::fs::remove_file(root.join("source")).unwrap();
        assert!(provider.fingerprint(&id, 200003).is_err());
        assert!(
            provider
                .fingerprint(&AssetId("../escape".into()), 1)
                .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn actual_files_are_bounded_and_changes_detected() {
        let root = std::env::temp_dir().join(format!(
            "voxy-inputs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("source"), [1, 2]).unwrap();
        let provider = FileInputs::new(&root).unwrap();
        let id = AssetId("source".into());
        let mut inputs = ImportInputs::new(1, 2);
        inputs
            .read(id.clone(), |id, limit| provider.read(id, limit))
            .unwrap();
        assert_eq!(
            inputs.validate(|id, limit| provider.read(id, limit)),
            Ok(())
        );
        std::fs::write(root.join("source"), [2, 1]).unwrap();
        assert_eq!(
            inputs.validate(|id, limit| provider.read(id, limit)),
            Err(InputError::Changed(id.clone()))
        );
        assert!(provider.read(&id, 1).is_err());
        assert!(provider.read(&AssetId("../source".into()), 2).is_err());
        assert!(
            provider
                .read(&AssetId(root.to_string_lossy().into_owned()), 2)
                .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn source_stamp_is_metadata_only_and_preserves_root_limits() {
        let root = std::env::temp_dir().join(format!(
            "voxy-source-stamp-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("source"), b"abc").unwrap();
        let provider = FileInputs::new(&root).unwrap();
        let id = AssetId("source".into());
        let first = provider.source_stamp(&id, 8).unwrap().unwrap();
        assert_eq!(first.len, 3);
        assert!(first.modified.is_some());
        assert_eq!(first.digest, None);
        assert_eq!(provider.source_stamp(&id, 8).unwrap(), Some(first));
        // A size change is detected from metadata without reading the file.
        std::fs::write(root.join("source"), b"abcde").unwrap();
        let second = provider.source_stamp(&id, 8).unwrap().unwrap();
        assert_eq!(second.len, 5);
        assert_ne!(second, first);
        assert_eq!(
            provider
                .source_stamp(&AssetId("missing".into()), 8)
                .unwrap(),
            None
        );
        assert!(
            provider
                .source_stamp(&AssetId("../escape".into()), 8)
                .is_err()
        );
        assert!(provider.source_stamp(&id, 2).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
