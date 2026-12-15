//! An ordinary Cargo application with the same inputs as tools/create-rust-game.py.
//!
//! The embedded workspace edits a bounded source tree. `src/main.rs` is
//! required; up to [`MAX_FILES`] regular `.rs` files under `src/` are loaded,
//! nested at most [`MAX_DEPTH`] directories deep. Each file is limited to
//! [`MAX_SOURCE`] bytes and the whole source set to [`MAX_TOTAL`] bytes.
//! Symlinks, non-regular entries, non-`.rs` files, non-UTF-8 names or content,
//! paths escaping `src/` and malformed cache directories are rejected. The
//! editor's own `.voxy-cache` lock directories are ignored after checking that
//! they only contain regular `authoring-*.lock` files. Regular
//! `.voxy-authoring-<pid>-<serial>.tmp` files, which an interrupted atomic save
//! can leave beside its target, are also ignored; every other non-`.rs` entry
//! is rejected.
//!
//! Files are ordered with `src/main.rs` first and then by relative path, so
//! the file list and revision hashes are deterministic.
use super::Result;
use crate::{autosave::lock_authoring_file, mcp::state::read_bounded};
use std::{
    ffi::OsStr,
    fs,
    path::{Component, Path, PathBuf},
};

pub(super) const MAX_SOURCE: usize = 256 * 1024;
pub(super) const MAX_FILES: usize = 32;
pub(super) const MAX_TOTAL: usize = 1024 * 1024;
pub(super) const MAX_DEPTH: usize = 8;
const MAX_MANIFEST: usize = 1024 * 1024;
pub(super) const MAIN: &str = "src/main.rs";
const CACHE: &str = ".voxy-cache";
const CHANGED: &str = "Game files changed. Reload and review the saved files before building.";

fn regular(path: &Path) -> Result<()> {
    if path.symlink_metadata().is_ok_and(|m| m.is_file()) {
        Ok(())
    } else {
        Err(format!("Expected a regular file at {}", path.display()).into())
    }
}

fn invalid_source_path(rel: &str) -> Box<dyn std::error::Error> {
    format!("Invalid Rust source path: {rel:?}").into()
}

fn changed_on_disk(rel: &str) -> Box<dyn std::error::Error> {
    format!("{rel} changed on disk. Copy your changes before reloading.").into()
}

/// Exact lowercase `.rs` extension, matching Cargo's module lookup on every
/// platform while keeping revision checks case-sensitive.
fn is_rust_source(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|extension| extension == "rs")
}

/// Exact temporary-file pattern used by `voxy_assets::save_atomic_file`: a
/// crash before the atomic rename can leave one behind next to its target.
/// Only regular files with this precise numeric name are ignored.
fn is_atomic_temp(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(".voxy-authoring-") else {
        return false;
    };
    let Some(stem) = rest.strip_suffix(".tmp") else {
        return false;
    };
    let Some((pid, serial)) = stem.split_once('-') else {
        return false;
    };
    !pid.is_empty()
        && !serial.is_empty()
        && pid.bytes().all(|byte| byte.is_ascii_digit())
        && serial.bytes().all(|byte| byte.is_ascii_digit())
}

/// Source names are shown in the selector and revision messages, so they must
/// be valid UTF-8 even on filesystems that accept arbitrary bytes.
pub(super) fn name_text<'a>(name: &'a OsStr, dir: &Path) -> Result<&'a str> {
    name.to_str()
        .ok_or_else(|| format!("Source names must be valid UTF-8 under {}", dir.display()).into())
}

/// Validates a source path relative to the project root. Only forward-slash
/// paths below `src/` ending in `.rs` are accepted; absolute paths, drive
/// prefixes, `..`, `.`, backslashes and the editor cache are rejected.
pub(super) fn relative_path(rel: &str) -> Result<PathBuf> {
    let mut parts = rel.split('/');
    if parts.next() != Some("src")
        || !is_rust_source(rel)
        || rel.contains('\\')
        || rel.contains(':')
    {
        return Err(invalid_source_path(rel));
    }
    let mut path = PathBuf::from("src");
    let mut nested = false;
    for part in parts {
        if part.is_empty() || part == "." || part == ".." || part == CACHE {
            return Err(invalid_source_path(rel));
        }
        path.push(part);
        nested = true;
    }
    if !nested {
        return Err(invalid_source_path(rel));
    }
    Ok(path)
}

/// Normalizes a user-supplied path relative to `src/` (an optional leading
/// `src/` is accepted) and validates it with the same strict rules as loaded
/// sources.
fn create_relative_path(input: &str) -> Result<(String, PathBuf)> {
    let input = input.trim();
    let relative = input.strip_prefix("src/").unwrap_or(input);
    if relative.is_empty() || relative.chars().any(char::is_control) {
        return Err(
            "Enter a relative .rs path under src/, for example game.rs or player/mod.rs.".into(),
        );
    }
    let rel = format!("src/{relative}");
    let path = relative_path(&rel).map_err(|_| {
        format!("Invalid source path {input:?}: enter a relative .rs path under src/.")
    })?;
    Ok((rel, path))
}

/// Initial content for a newly created source file.
fn module_template(rel: &str) -> String {
    let stem = rel.strip_prefix("src/").unwrap_or(rel);
    let stem = stem.strip_suffix(".rs").unwrap_or(stem);
    let mut parts = stem.rsplit('/');
    let last = parts.next().unwrap_or(stem);
    let module = if last == "mod" {
        parts.next().unwrap_or(last)
    } else {
        last
    };
    format!("// {module} module for the Rust game.\n")
}

fn check_create_target(path: &Path, rel: &str) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            Err(format!("Symlinks are not allowed in the Rust game sources: {rel}").into())
        }
        Ok(_) => Err(format!("{rel} already exists.").into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Cannot inspect {rel}: {error}").into()),
    }
}

fn remove_created_dirs(dirs: &[PathBuf]) {
    for dir in dirs.iter().rev() {
        let _ = fs::remove_dir(dir);
    }
}

/// Creates missing parent directories one component at a time below `src/`,
/// rejecting symlinks and non-directories. Returns the directories it created
/// so failures can roll them back.
fn ensure_create_dirs(root: &Path, canonical_src: &Path, relative: &Path) -> Result<Vec<PathBuf>> {
    let components: Vec<_> = relative.components().collect();
    let mut current = root.to_path_buf();
    let mut created = Vec::new();
    for component in components.iter().take(components.len().saturating_sub(1)) {
        let Component::Normal(part) = component else {
            return Err(invalid_source_path(&relative.to_string_lossy()));
        };
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    remove_created_dirs(&created);
                    return Err(format!(
                        "Symlinks are not allowed in the Rust game sources: {}",
                        current.display()
                    )
                    .into());
                }
                if !meta.is_dir() {
                    remove_created_dirs(&created);
                    return Err(format!("Expected a directory at {}.", current.display()).into());
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if let Err(error) = fs::create_dir(&current) {
                    remove_created_dirs(&created);
                    return Err(
                        format!("Cannot create directory {}: {error}", current.display()).into(),
                    );
                }
                if !fs::symlink_metadata(&current).is_ok_and(|meta| meta.is_dir()) {
                    remove_created_dirs(&created);
                    return Err(format!(
                        "Cannot create an ordinary directory at {}.",
                        current.display()
                    )
                    .into());
                }
                created.push(current.clone());
            }
            Err(error) => {
                remove_created_dirs(&created);
                return Err(format!("Cannot inspect {}: {error}", current.display()).into());
            }
        }
    }
    let canonical = match current.canonicalize() {
        Ok(path) => path,
        Err(error) => {
            remove_created_dirs(&created);
            return Err(format!("Cannot resolve {}: {error}", current.display()).into());
        }
    };
    if !canonical.starts_with(canonical_src) {
        remove_created_dirs(&created);
        return Err("Source path escapes src/.".into());
    }
    Ok(created)
}

fn cache_lock_only(cache: &Path) -> bool {
    let Ok(entries) = fs::read_dir(cache) else {
        return false;
    };
    let mut locks = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            return false;
        };
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return false;
        };
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            return false;
        };
        let is_lock = Path::new(name)
            .extension()
            .is_some_and(|extension| extension == "lock");
        if !meta.is_file() || !name.starts_with("authoring-") || !is_lock {
            return false;
        }
        locks.push(entry.path());
    }
    for lock in locks {
        if fs::remove_file(lock).is_err() {
            return false;
        }
    }
    fs::remove_dir(cache).is_ok()
}

fn remove_empty_dir(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            return false;
        };
        names.push(entry.file_name());
    }
    match names.as_slice() {
        [] => fs::remove_dir(dir).is_ok(),
        [name] if name.to_str() == Some(CACHE) => {
            let cache = dir.join(CACHE);
            let Ok(meta) = fs::symlink_metadata(&cache) else {
                return false;
            };
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return false;
            }
            cache_lock_only(&cache) && fs::remove_dir(dir).is_ok()
        }
        _ => false,
    }
}

/// Best-effort removal of empty parent directories below `src/` after a file
/// is deleted. Never removes `src` itself or follows symlinks out of it.
fn remove_empty_parents(root: &Path, rel: &str) {
    let Ok(relative) = relative_path(rel) else {
        return;
    };
    let src = root.join("src");
    let Ok(canonical_src) = src.canonicalize() else {
        return;
    };
    let components: Vec<_> = relative
        .components()
        .map(|component| component.as_os_str().to_os_string())
        .collect();
    if components.len() < 3 {
        return;
    }
    for end in (1..components.len() - 1).rev() {
        let mut dir = root.to_path_buf();
        for part in &components[..=end] {
            dir.push(part);
        }
        let Ok(meta) = fs::symlink_metadata(&dir) else {
            break;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            break;
        }
        let Ok(canonical) = dir.canonicalize() else {
            break;
        };
        if canonical == canonical_src || !canonical.starts_with(&canonical_src) {
            break;
        }
        if !remove_empty_dir(&dir) {
            break;
        }
    }
}

/// Reads a regular source file with the per-file byte limit and strict UTF-8.
fn read_source(path: &Path, rel: &str) -> Result<String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("Cannot inspect {rel}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("Expected a regular file at {}.", path.display()).into());
    }
    if meta.len() > MAX_SOURCE as u64 {
        return Err(format!("{rel} exceeds the 256 KiB editor limit.").into());
    }
    let bytes = read_bounded(path, MAX_SOURCE).map_err(|error| {
        if error.contains("exceeds") {
            format!("{rel} exceeds the 256 KiB editor limit.")
        } else {
            format!("Cannot read {rel}: {error}")
        }
    })?;
    String::from_utf8(bytes).map_err(|_| format!("{rel} is not valid UTF-8.").into())
}

/// Resolves the current path of a loaded source file without following links
/// out of `src/`. Used before saving and revision checks.
fn source_path(root: &Path, rel: &str) -> Result<PathBuf> {
    let relative = relative_path(rel)?;
    let src = root.join("src");
    if !root.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !src.symlink_metadata().is_ok_and(|m| m.is_dir())
    {
        return Err("The project and src must be ordinary directories.".into());
    }
    let path = root.join(&relative);
    let mut current = root.to_path_buf();
    let count = relative.components().count();
    for (index, component) in relative.components().enumerate() {
        let Component::Normal(part) = component else {
            return Err(invalid_source_path(rel));
        };
        current.push(part);
        let meta = fs::symlink_metadata(&current)
            .map_err(|_| format!("Expected a regular file at {}.", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("Symlinks are not allowed in the Rust game sources: {rel}").into());
        }
        let last = index + 1 == count;
        if (last && !meta.is_file()) || (!last && !meta.is_dir()) {
            return Err(format!("Expected a regular file at {}.", path.display()).into());
        }
    }
    let canonical = path.canonicalize()?;
    let canonical_src = src.canonicalize()?;
    if !canonical.starts_with(&canonical_src) {
        return Err(format!("Source path escapes src/: {rel}").into());
    }
    Ok(path)
}

/// The editor's lock files live in `.voxy-cache` directories under `src/`.
/// Only expected regular lock files are tolerated there.
fn check_cache(path: &Path, rel: &str) -> Result<()> {
    let entries = fs::read_dir(path).map_err(|e| format!("Cannot read {rel}: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Cannot read {rel}: {e}"))?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(format!("Unexpected entry in editor cache {rel}.").into());
        };
        let entry_rel = format!("{rel}/{name}");
        let meta = fs::symlink_metadata(entry.path())
            .map_err(|e| format!("Cannot inspect {entry_rel}: {e}"))?;
        let lock_extension = Path::new(name)
            .extension()
            .is_some_and(|extension| extension == "lock");
        if !meta.is_file() || !name.starts_with("authoring-") || !lock_extension {
            return Err(format!("Unexpected entry in editor cache {entry_rel}.").into());
        }
    }
    Ok(())
}

fn walk_sources(
    src_root: &Path,
    dir: &Path,
    parent_rel: &str,
    depth: usize,
    files: &mut Vec<(String, PathBuf)>,
) -> Result<()> {
    let mut entries = fs::read_dir(dir)
        .map_err(|e| format!("Cannot read {}: {e}", dir.display()))?
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(|e| format!("Cannot read {}: {e}", dir.display()))?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let name = name_text(&name, dir)?;
        if name.contains(['\\', ':']) || name == "." || name == ".." {
            return Err(invalid_source_path(&format!("{parent_rel}/{name}")));
        }
        let rel = format!("{parent_rel}/{name}");
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| format!("Cannot inspect {rel}: {e}"))?;
        let kind = meta.file_type();
        if kind.is_symlink() {
            return Err(format!("Symlinks are not allowed in the Rust game sources: {rel}").into());
        }
        if kind.is_dir() {
            if name == CACHE {
                check_cache(&path, &rel)?;
                continue;
            }
            if depth >= MAX_DEPTH {
                return Err(
                    format!("{rel} exceeds the {MAX_DEPTH}-directory source depth limit.").into(),
                );
            }
            walk_sources(src_root, &path, &rel, depth + 1, files)?;
        } else if kind.is_file() {
            if is_atomic_temp(name) {
                continue;
            }
            if !is_rust_source(name) {
                return Err(
                    format!("Only .rs source files are allowed under src/: found {rel}").into(),
                );
            }
            relative_path(&rel)?;
            if files.len() >= MAX_FILES {
                return Err(
                    format!("Rust game sources exceed the {MAX_FILES} file editor limit.").into(),
                );
            }
            let canonical = path
                .canonicalize()
                .map_err(|e| format!("Cannot resolve {rel}: {e}"))?;
            if !canonical.starts_with(src_root) {
                return Err(format!("Source path escapes src/: {rel}").into());
            }
            files.push((rel, path));
        } else {
            return Err(format!(
                "Only regular .rs files and directories are allowed under src/: found {rel}"
            )
            .into());
        }
    }
    Ok(())
}

/// Collects the bounded, deterministically ordered source paths under `src/`.
fn collect_sources(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    let src = root.join("src");
    if !root.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !src.symlink_metadata().is_ok_and(|m| m.is_dir())
    {
        return Err("The project and src must be ordinary directories.".into());
    }
    let canonical_src = src.canonicalize()?;
    if !canonical_src.starts_with(root) {
        return Err("The Rust game src directory escapes the project.".into());
    }
    let mut files = Vec::new();
    walk_sources(&canonical_src, &canonical_src, "src", 0, &mut files)?;
    if !files.iter().any(|(rel, _)| rel == MAIN) {
        return Err("The Rust game must contain src/main.rs.".into());
    }
    files.sort_by(|(a, _), (b, _)| (a != MAIN, a.as_str()).cmp(&(b != MAIN, b.as_str())));
    Ok(files)
}

/// Loads every source file, enforcing the total size bound.
fn load_sources(root: &Path) -> Result<Vec<(String, String)>> {
    let paths = collect_sources(root)?;
    let mut total = 0usize;
    let mut files = Vec::with_capacity(paths.len());
    for (rel, path) in paths {
        let code = read_source(&path, &rel)?;
        total = total
            .checked_add(code.len())
            .ok_or("Rust game sources exceed the 1 MiB total editor limit.")?;
        if total > MAX_TOTAL {
            return Err("Rust game sources exceed the 1 MiB total editor limit.".into());
        }
        files.push((rel, code));
    }
    Ok(files)
}

fn digest<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new();
    for (rel, code) in files {
        hasher.update(&(rel.len() as u64).to_le_bytes());
        hasher.update(rel.as_bytes());
        hasher.update(&(code.len() as u64).to_le_bytes());
        hasher.update(code.as_bytes());
    }
    hasher.finalize()
}

fn configuration(root: &Path) -> Result<blake3::Hash> {
    let mut hash = blake3::Hasher::new();
    for name in ["Cargo.toml", "Cargo.lock", "project.voxy"] {
        let file = root.join(name);
        regular(&file)?;
        let content = read_bounded(&file, MAX_MANIFEST)?;
        if content.is_empty() {
            return Err(format!("Empty {name}").into());
        }
        hash.update(blake3::hash(&content).as_bytes());
    }
    Ok(hash.finalize())
}

#[derive(Debug)]
pub(super) struct SourceFile {
    pub(super) rel: String,
    pub(super) code: String,
    saved: String,
}

impl SourceFile {
    pub(super) fn dirty(&self) -> bool {
        self.code != self.saved
    }
}

#[derive(Debug)]
pub(super) struct Source {
    pub(super) root: PathBuf,
    pub(super) files: Vec<SourceFile>,
    active: usize,
    configuration: blake3::Hash,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Revision {
    pub(super) root: PathBuf,
    sources: blake3::Hash,
    configuration: blake3::Hash,
}

impl Revision {
    pub(super) fn check(&self) -> Result<()> {
        let configuration = configuration(&self.root)?;
        if configuration != self.configuration {
            return Err(CHANGED.into());
        }
        let Ok(sources) = load_sources(&self.root) else {
            return Err(CHANGED.into());
        };
        if digest(
            sources
                .iter()
                .map(|(rel, code)| (rel.as_str(), code.as_str())),
        ) != self.sources
        {
            return Err(CHANGED.into());
        }
        Ok(())
    }
}

impl Source {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let location = if path.is_dir() {
            path
        } else if path
            .file_name()
            .is_some_and(|f| f == "project.voxy" || f == "Cargo.toml")
        {
            regular(path)?;
            path.parent().ok_or("Missing project directory")?
        } else {
            return Err("Choose a Voxy Rust game directory, Cargo.toml or project.voxy.".into());
        };
        let root = location.canonicalize()?;
        let configuration = configuration(&root)?;
        let files: Vec<SourceFile> = load_sources(&root)?
            .into_iter()
            .map(|(rel, code)| SourceFile {
                rel,
                saved: code.clone(),
                code,
            })
            .collect();
        let active = files
            .iter()
            .position(|file| file.rel == MAIN)
            .ok_or("The Rust game must contain src/main.rs.")?;
        Ok(Self {
            root,
            files,
            active,
            configuration,
        })
    }

    pub(super) fn active(&self) -> &SourceFile {
        &self.files[self.active]
    }

    pub(super) fn active_mut(&mut self) -> &mut SourceFile {
        &mut self.files[self.active]
    }

    pub(super) fn active_index(&self) -> usize {
        self.active
    }

    /// Selects a file by list position. Out-of-range indices are ignored.
    pub(super) fn select(&mut self, index: usize) -> bool {
        if index < self.files.len() {
            self.active = index;
            true
        } else {
            false
        }
    }

    /// Moves to the next (`forward`) or previous file, wrapping at the ends.
    pub(super) fn step(&mut self, forward: bool) -> bool {
        let count = self.files.len();
        if count < 2 {
            return false;
        }
        self.active = if forward {
            (self.active + 1) % count
        } else {
            (self.active + count - 1) % count
        };
        true
    }

    pub(super) fn dirty(&self) -> bool {
        self.files.iter().any(SourceFile::dirty)
    }

    pub(super) fn dirty_count(&self) -> usize {
        self.files.iter().filter(|file| file.dirty()).count()
    }

    pub(super) fn dirty_rels(&self) -> Vec<&str> {
        self.files
            .iter()
            .filter(|file| file.dirty())
            .map(|file| file.rel.as_str())
            .collect()
    }

    /// Validates size limits for the dirty buffers before any write occurs.
    fn check_save_limits(&self, dirty: &[usize]) -> Result<()> {
        for &index in dirty {
            let file = &self.files[index];
            if file.code.len() > MAX_SOURCE {
                return Err(format!("{} exceeds the 256 KiB editor limit.", file.rel).into());
            }
        }
        let total: usize = self.files.iter().map(|file| file.code.len()).sum();
        if total > MAX_TOTAL {
            return Err("Rust game sources exceed the 1 MiB total editor limit.".into());
        }
        Ok(())
    }

    /// Resolves the file on disk and verifies that the saved baseline still
    /// matches it, without creating locks or writing anything.
    fn check_file(&self, index: usize) -> Result<PathBuf> {
        let rel = self
            .files
            .get(index)
            .ok_or("Choose a source file.")?
            .rel
            .as_str();
        let path = source_path(&self.root, rel).map_err(|_| changed_on_disk(rel))?;
        let current = read_source(&path, rel).map_err(|_| changed_on_disk(rel))?;
        if current != self.files[index].saved {
            return Err(changed_on_disk(rel));
        }
        Ok(path)
    }

    /// Takes the authoring lock and re-verifies the disk baseline under it.
    /// The returned lock is held by the caller until the write completes.
    fn lock_file(&self, index: usize) -> Result<(PathBuf, fs::File)> {
        let path = self.check_file(index)?;
        let guard = lock_authoring_file(&path)?;
        let rel = self.files[index].rel.as_str();
        let current = read_source(&path, rel).map_err(|_| changed_on_disk(rel))?;
        if current != self.files[index].saved {
            return Err(changed_on_disk(rel));
        }
        Ok((path, guard))
    }

    fn write_file(&mut self, index: usize, path: &Path) -> Result<()> {
        voxy_assets::save_atomic_file(path, self.files[index].code.as_bytes(), MAX_SOURCE)?;
        let code = self.files[index].code.clone();
        self.files[index].saved = code;
        Ok(())
    }

    fn save_file(&mut self, index: usize) -> Result<()> {
        let dirty = self
            .files
            .get(index)
            .ok_or("Choose a source file.")?
            .dirty();
        if dirty {
            self.check_save_limits(&[index])?;
        }
        let (path, _guard) = self.lock_file(index)?;
        if dirty {
            self.write_file(index, &path)?;
        }
        Ok(())
    }

    /// Saves the active buffer atomically and returns its relative path.
    pub(super) fn save(&mut self) -> Result<String> {
        let index = self.active;
        self.save_file(index)?;
        Ok(self.files[index].rel.clone())
    }

    /// Saves every dirty buffer in list order and returns the saved paths.
    /// Limits and disk conflicts are preflighted for the whole dirty set before
    /// the first write, so a conflict leaves every file and buffer untouched.
    pub(super) fn save_all(&mut self) -> Result<Vec<String>> {
        let dirty: Vec<usize> = self
            .files
            .iter()
            .enumerate()
            .filter_map(|(index, file)| file.dirty().then_some(index))
            .collect();
        if dirty.is_empty() {
            return Ok(Vec::new());
        }
        self.check_save_limits(&dirty)?;
        // Read-only conflict preflight for the whole dirty set before taking
        // locks or writing, so a stale conflict leaves the disk and every
        // buffer untouched (not even an editor cache directory is created).
        for &index in &dirty {
            self.check_file(index)?;
        }
        let mut prepared = Vec::with_capacity(dirty.len());
        for &index in &dirty {
            prepared.push((index, self.lock_file(index)?));
        }
        let mut saved = Vec::with_capacity(prepared.len());
        for (index, (path, _guard)) in prepared {
            self.write_file(index, &path)?;
            saved.push(self.files[index].rel.clone());
        }
        Ok(saved)
    }

    /// Creates a new `.rs` source file under `src/` from the standard module
    /// template, inserts it in sorted order and selects it. The path is
    /// relative to `src/`; an optional leading `src/` is accepted.
    pub(super) fn create_file(&mut self, input: &str) -> Result<usize> {
        let (rel, relative) = create_relative_path(input)?;
        let depth = relative.components().count().saturating_sub(2);
        if depth > MAX_DEPTH {
            return Err(
                format!("{rel} exceeds the {MAX_DEPTH}-directory source depth limit.").into(),
            );
        }
        if self.files.len() >= MAX_FILES {
            return Err(
                format!("Rust game sources exceed the {MAX_FILES} file editor limit.").into(),
            );
        }
        let content = module_template(&rel);
        if content.len() > MAX_SOURCE {
            return Err(format!("{rel} exceeds the 256 KiB editor limit.").into());
        }
        let total = self
            .files
            .iter()
            .map(|file| file.code.len())
            .try_fold(content.len(), usize::checked_add)
            .ok_or("Rust game sources exceed the 1 MiB total editor limit.")?;
        if total > MAX_TOTAL {
            return Err("Rust game sources exceed the 1 MiB total editor limit.".into());
        }
        if self.files.iter().any(|file| file.rel == rel) {
            return Err(format!("{rel} already exists.").into());
        }
        let src = self.root.join("src");
        if !self.root.symlink_metadata().is_ok_and(|meta| meta.is_dir())
            || !src.symlink_metadata().is_ok_and(|meta| meta.is_dir())
        {
            return Err("The project and src must be ordinary directories.".into());
        }
        let canonical_src = src.canonicalize()?;
        if !canonical_src.starts_with(&self.root) {
            return Err("The Rust game src directory escapes the project.".into());
        }
        let path = self.root.join(&relative);
        check_create_target(&path, &rel)?;
        let created = ensure_create_dirs(&self.root, &canonical_src, &relative)?;
        let written: Result<()> = (|| {
            check_create_target(&path, &rel)?;
            let parent = path.parent().ok_or("Missing source parent directory")?;
            if !parent.canonicalize()?.starts_with(&canonical_src) {
                return Err(format!("Source path escapes src/: {rel}").into());
            }
            voxy_assets::save_atomic_new_file(&path, content.as_bytes(), MAX_SOURCE)?;
            Ok(())
        })();
        if let Err(error) = written {
            remove_created_dirs(&created);
            return Err(error);
        }
        let file = SourceFile {
            rel: rel.clone(),
            saved: content.clone(),
            code: content,
        };
        let position = self.files.partition_point(|existing| {
            (existing.rel.as_str() != MAIN, existing.rel.as_str())
                < (file.rel.as_str() != MAIN, file.rel.as_str())
        });
        self.files.insert(position, file);
        self.active = position;
        Ok(position)
    }

    /// Deletes a known non-main source file after verifying it is still a
    /// regular, contained file whose disk content matches the saved baseline.
    /// Dirty buffers are allowed here because the UI confirms before calling.
    pub(super) fn delete_file(&mut self, index: usize) -> Result<String> {
        let rel = self
            .files
            .get(index)
            .ok_or("Choose a source file.")?
            .rel
            .clone();
        if rel == MAIN {
            return Err("src/main.rs is required and cannot be deleted.".into());
        }
        let path = source_path(&self.root, &rel)?;
        let current = read_source(&path, &rel)?;
        if current != self.files[index].saved {
            return Err(changed_on_disk(&rel));
        }
        fs::remove_file(&path).map_err(|error| format!("Cannot delete {rel}: {error}"))?;
        let removed_active = self.active == index;
        self.files.remove(index);
        if self.active > index {
            self.active -= 1;
        } else if removed_active {
            self.active = index.min(self.files.len() - 1);
        }
        remove_empty_parents(&self.root, &rel);
        Ok(rel)
    }

    pub(super) fn revision(&self) -> Result<Revision> {
        if self.dirty() {
            return Err("Save your changes before building.".into());
        }
        Ok(Revision {
            root: self.root.clone(),
            sources: digest(
                self.files
                    .iter()
                    .map(|file| (file.rel.as_str(), file.saved.as_str())),
            ),
            configuration: self.configuration,
        })
    }
}

pub(super) fn cargo_manifest(engine: &Path) -> Result<String> {
    let root = engine.canonicalize()?;
    let mut manifest = include_str!("../../../../../examples/host-game/Cargo.toml").to_owned();
    for dependency in [
        "crates/voxy_editor",
        "crates/voxy_scene",
        "vendor/wgpu",
        "vendor/wgpu-hal",
    ] {
        let path = root.join(dependency);
        regular(&path.join("Cargo.toml"))?;
        let marker = format!("\"../../{dependency}\"");
        if manifest.matches(&marker).count() != 1 {
            return Err(format!("Missing dependency {dependency} in the Rust template").into());
        }
        let text = path
            .to_str()
            .ok_or("Use a UTF-8 path to the Voxy sources.")?;
        #[cfg(windows)]
        let text = text.strip_prefix(r"\\?\").unwrap_or(text);
        manifest = manifest.replace(&marker, &serde_json::to_string(text)?);
    }
    Ok(manifest)
}

pub(super) fn create(engine: &Path, root: &Path) -> Result<Source> {
    let manifest = cargo_manifest(engine)?;
    let files = [
        ("Cargo.toml", manifest.as_bytes()),
        (
            "Cargo.lock",
            include_bytes!("../../../../../examples/host-game/Cargo.lock"),
        ),
        (
            "rust-toolchain.toml",
            include_bytes!("../../../../../rust-toolchain.toml"),
        ),
        (
            "src/main.rs",
            include_bytes!("../../../../../examples/host-game/src/main.rs"),
        ),
        (
            "project.voxy",
            include_bytes!("../../../../../examples/host-game/project.voxy"),
        ),
        (
            "main.scene.json",
            include_bytes!("../../../../../examples/host-game/main.scene.json"),
        ),
        (
            "assets.json",
            include_bytes!("../../../../../examples/host-game/assets.json"),
        ),
        (
            "triangle.obj",
            include_bytes!("../../../../../examples/host-game/triangle.obj"),
        ),
        (
            ".gitignore",
            include_bytes!("../../../../../examples/host-game/.gitignore"),
        ),
        (
            "README.md",
            include_bytes!("../../../../../examples/host-game/README.md"),
        ),
    ];
    fs::create_dir(root)?;
    let mut created = Vec::new();
    let result = (|| {
        fs::create_dir(root.join("src"))?;
        for (name, data) in files {
            let path = root.join(name);
            voxy_assets::save_atomic_new_file(&path, data, MAX_MANIFEST)?;
            created.push(path);
        }
        Source::open(root)
    })();
    if result.is_err() {
        for path in created {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(root.join("src"));
        let _ = fs::remove_dir(root);
    }
    result
}
