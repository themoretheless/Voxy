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
        let bytes = self.source.read_bytes(key)?;
        let text = std::str::from_utf8(&bytes).map_err(|e| format!("OBJ UTF-8 error: {e}"))?;
        let mesh = parse_obj(text)?;
        let handle = self.meshes.insert(mesh);
        let mtime = self.source.modified(key);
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
        let bytes = self.source.read_bytes(key)?;
        let clip = parse_wav(&bytes)?;
        let handle = self.clips.insert(clip);
        let mtime = self.source.modified(key);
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

    /// Re-reads any watched asset whose source `mtime` changed, updating its `Handle<T>` slot in place.
    pub fn poll_hot_reload(&mut self) -> Vec<String> {
        let mut reloaded = Vec::new();
        let keys: Vec<String> = self.watched.keys().cloned().collect();
        for key in keys {
            let cur_mtime = self.source.modified(&key);
            let Some(prev) = self.watched.get(&key) else {
                continue;
            };
            if cur_mtime.is_none() || cur_mtime == prev.mtime {
                continue;
            }
            let (mesh_h, audio_h) = (prev.mesh, prev.audio);
            let Ok(bytes) = self.source.read_bytes(&key) else {
                continue;
            };
            let mut ok = false;
            if let Some(h) = mesh_h
                && let Ok(text) = std::str::from_utf8(&bytes)
                && let Ok(mesh) = parse_obj(text)
            {
                ok = self.meshes.replace(h, mesh);
            }
            if let Some(h) = audio_h
                && let Ok(clip) = parse_wav(&bytes)
            {
                ok = self.clips.replace(h, clip) || ok;
            }
            if ok {
                if let Some(entry) = self.watched.get_mut(&key) {
                    entry.mtime = cur_mtime;
                }
                reloaded.push(key);
            }
        }
        reloaded
    }
}
