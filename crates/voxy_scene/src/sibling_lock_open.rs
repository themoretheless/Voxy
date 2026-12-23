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
///
/// Windows also reports `PermissionDenied` while a just-removed lock file is in
/// delete-pending state (another process still holds an open handle to it).
/// Those transient denials are retried briefly so contention on a vanishing
/// lock resolves to `AlreadyExists`, while a persistent read-only directory
/// still returns its original `PermissionDenied` error.
pub(crate) fn open_new_lock_file(path: &Path) -> io::Result<File> {
    const DENIED_RETRIES: usize = 10;
    for attempt in 0..=DENIED_RETRIES {
        match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(file) => return Ok(file),
            Err(source) if source.kind() == io::ErrorKind::PermissionDenied => {
                if path.exists() {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!("lock path already exists (contention): {source}"),
                    ));
                }
                if attempt == DENIED_RETRIES {
                    return Err(source);
                }
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            Err(source) => return Err(source),
        }
    }
    unreachable!()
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

    #[cfg(unix)]
    #[test]
    fn read_only_directory_denial_is_preserved() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!(
            "voxy-lock-ro-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        if std::fs::write(dir.join(".probe"), b"x").is_err() {
            let target = dir.join("item.lock");
            let error = open_new_lock_file(&target).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        }
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
