//! Exclusive lock-file creation shared by sibling lock acquisition.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

/// Creates a new exclusive lock file at `path`.
///
/// On Windows `CreateFile(CREATE_NEW)` on an existing directory (or another
/// non-writable existing entry at the lock path) fails with `PermissionDenied`
/// rather than `AlreadyExists`. Since the lock path already exists, that is lock
/// contention and is normalized to `AlreadyExists`; permission failures where
/// no lock entry exists are returned unchanged.
pub(crate) fn open_new_lock_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| {
            if source.kind() == io::ErrorKind::PermissionDenied && path.exists() {
                io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("lock path already exists (contention): {source}"),
                )
            } else {
                source
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_at_lock_path_reports_contention() {
        let dir = std::env::temp_dir().join(format!(
            "voxy-lock-open-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("item.lock");
        std::fs::create_dir(&target).unwrap();

        let error = open_new_lock_file(&target).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
