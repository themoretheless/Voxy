use crate::{AssetStorage, AudioClip, Handle, MeshData, PakReader, parse_obj, parse_wav};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub trait AssetSource: std::fmt::Debug {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String>;
    fn modified(&self, _key: &str) -> Option<SystemTime> {
        None
    }
}

#[derive(Clone, Debug)]
pub struct FilesystemSource {
    pub root: PathBuf,
}

impl FilesystemSource {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn resolve(&self, key: &str) -> PathBuf {
        self.root.join(key)
    }
}

impl AssetSource for FilesystemSource {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        std::fs::read(self.resolve(key)).map_err(|e| format!("failed to read `{key}`: {e}"))
    }

    fn modified(&self, key: &str) -> Option<SystemTime> {
        std::fs::metadata(self.resolve(key)).ok()?.modified().ok()
    }
}

#[derive(Clone, Debug)]
pub struct PakSource {
    reader: PakReader,
    prefix: String,
}

impl PakSource {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        Ok(Self::from_reader(PakReader::open(path)?))
    }

    pub fn from_reader(reader: PakReader) -> Self {
        Self::with_prefix(reader, "")
    }

    /// Resolves every key under `prefix` inside the archive (e.g. `assets/`).
    pub fn with_prefix(reader: PakReader, prefix: impl Into<String>) -> Self {
        Self {
            reader,
            prefix: prefix.into(),
        }
    }
}

impl AssetSource for PakSource {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        self.reader
            .get(&format!("{}{key}", self.prefix))
            .map(<[u8]>::to_vec)
    }
}

#[derive(Debug)]
struct WatchEntry {
    mtime: Option<SystemTime>,
    mesh: Option<Handle<MeshData>>,
    audio: Option<Handle<AudioClip>>,
}

/// Unified asset server supporting both filesystem hot-reload (dev) and packed `.pak` (release).
#[derive(Debug)]
pub struct AssetServer {
    source: Box<dyn AssetSource>,
    pub meshes: AssetStorage<MeshData>,
    pub clips: AssetStorage<AudioClip>,
    watched: HashMap<String, WatchEntry>,
}

impl AssetServer {
    pub fn new(source: Box<dyn AssetSource>) -> Self {
        Self {
            source,
            meshes: AssetStorage::new(),
            clips: AssetStorage::new(),
            watched: HashMap::new(),
        }
    }

    pub fn load_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        self.source.read_bytes(key)
    }

    pub fn load_obj(&mut self, key: &str) -> Result<Handle<MeshData>, String> {
        if let Some(entry) = self.watched.get(key)
            && let Some(h) = entry.mesh
        {
            return Ok(h);
        }
        // Taken first, so that a file that is still being written is read again.
        let mtime = self.source.modified(key);
        let bytes = self.source.read_bytes(key)?;
        let text = std::str::from_utf8(&bytes).map_err(|e| format!("OBJ UTF-8 error: {e}"))?;
        let mesh = parse_obj(text)?;
        let handle = self.meshes.insert(mesh);
        self.watched.insert(
            key.to_string(),
            WatchEntry {
                mtime,
                mesh: Some(handle),
                audio: None,
            },
        );
        Ok(handle)
    }

    pub fn load_wav(&mut self, key: &str) -> Result<Handle<AudioClip>, String> {
        if let Some(entry) = self.watched.get(key)
            && let Some(h) = entry.audio
        {
            return Ok(h);
        }
        // Taken first, so that a file that is still being written is read again.
        let mtime = self.source.modified(key);
        let bytes = self.source.read_bytes(key)?;
        let clip = parse_wav(&bytes)?;
        let handle = self.clips.insert(clip);
        self.watched.insert(
            key.to_string(),
            WatchEntry {
                mtime,
                mesh: None,
                audio: Some(handle),
            },
        );
        Ok(handle)
    }

    /// Forgets every asset whose file has changed or is gone and returns their keys. The next
    /// `load_*` reads the file again and tells what is wrong with it.
    pub fn forget_changed(&mut self) -> Vec<String> {
        let mut changed = Vec::new();
        self.watched.retain(|key, entry| {
            if self.source.modified(key) == entry.mtime {
                return true;
            }
            if let Some(mesh) = entry.mesh {
                self.meshes.remove(mesh);
            }
            if let Some(audio) = entry.audio {
                self.clips.remove(audio);
            }
            changed.push(key.clone());
            false
        });
        changed
    }
}
