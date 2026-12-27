use crate::obj::parse_obj_model;
use crate::{
    AssetReader, AssetStorage, AudioClip, Handle, ImageData, ImportSettings, ModelData, PakReader,
    WavHeader, decode_image, import_key, parse_gltf, resolve_uri,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::SystemTime;

pub trait AssetSource: std::fmt::Debug {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String>;
    /// Opens an asset to be read piece by piece. Without support for that it is read at once.
    fn open(&self, key: &str) -> Result<AssetReader, String> {
        self.read_bytes(key).map(AssetReader::from_bytes)
    }
    fn modified(&self, _key: &str) -> Option<SystemTime> {
        None
    }
    /// Whether to look for a file that need not be there.
    fn has(&self, _key: &str) -> bool {
        false
    }
    fn list(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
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

    fn open(&self, key: &str) -> Result<AssetReader, String> {
        AssetReader::open(&self.resolve(key)).map_err(|e| format!("failed to read `{key}`: {e}"))
    }

    fn modified(&self, key: &str) -> Option<SystemTime> {
        std::fs::metadata(self.resolve(key)).ok()?.modified().ok()
    }

    fn has(&self, key: &str) -> bool {
        self.resolve(key).is_file()
    }

    fn list(&self) -> Result<Vec<String>, String> {
        let mut names = Vec::new();
        if self.root.is_dir() {
            list_files(&self.root, "", &mut names)?;
        }
        names.sort();
        Ok(names)
    }
}

/// Collects `/`-separated names below `dir`, skipping hidden files and symlinks.
fn list_files(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("cannot read `{}`: {e}", dir.display());
    for entry in std::fs::read_dir(dir).map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let path = entry.path();
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| format!("asset name is not UTF-8: `{}`", path.display()))?;
        if name.starts_with('.') {
            continue;
        }
        let key = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(fail)?;
        if kind.is_dir() {
            list_files(&path, &format!("{key}/"), out)?;
        } else if kind.is_file() {
            out.push(key);
        }
    }
    Ok(())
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
        self.reader.read(&format!("{}{key}", self.prefix))
    }

    fn open(&self, key: &str) -> Result<AssetReader, String> {
        self.reader.stream(&format!("{}{key}", self.prefix))
    }

    fn has(&self, key: &str) -> bool {
        self.reader.contains(&format!("{}{key}", self.prefix))
    }

    fn list(&self) -> Result<Vec<String>, String> {
        let names = self.reader.list().into_iter();
        let names = names.filter_map(|name| name.strip_prefix(&self.prefix));
        Ok(names.map(str::to_string).collect())
    }
}

/// Makes the bytes of an asset file.
pub type Generator = fn() -> Vec<u8>;

/// A `.wav` file that is decoded while it plays.
#[derive(Debug)]
pub struct WavStream {
    pub header: WavHeader,
    file: AssetReader,
}

impl WavStream {
    pub fn new(file: AssetReader) -> Result<Self, String> {
        let header = WavHeader::read(&file)?;
        Ok(Self { header, file })
    }

    /// The whole sound at once.
    pub fn load(&self) -> Result<AudioClip, String> {
        Ok(AudioClip {
            sample_rate: self.header.sample_rate,
            channels: self.header.channels,
            samples: self.decode(0, self.header.frames)?,
        })
    }

    /// See `WavHeader::decode`.
    pub fn decode(&self, first: usize, count: usize) -> Result<Vec<f32>, String> {
        self.header.decode(&self.file, first, count)
    }
}

/// Files that are already in memory, for checks before they are written somewhere.
impl AssetSource for Rc<BTreeMap<String, Vec<u8>>> {
    fn read_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        let bytes = self.get(key).cloned();
        bytes.ok_or_else(|| format!("no such file in the asset folder: `{key}`"))
    }

    fn has(&self, key: &str) -> bool {
        self.contains_key(key)
    }

    fn list(&self) -> Result<Vec<String>, String> {
        Ok(self.keys().cloned().collect())
    }
}

/// Files that a program brings along. Those of the project come first.
pub type EmbeddedFiles = &'static [(&'static str, &'static [u8])];

#[derive(Clone, Copy, Debug)]
enum Loaded {
    Model(Handle<ModelData>),
    Image(Handle<ImageData>),
    /// Whoever asked for it holds it.
    Elsewhere,
    Text,
}

/// All files that an asset was made of, also those that would change it if they were there.
type Files = Vec<(String, Option<SystemTime>)>;

/// Unified asset server supporting both filesystem hot-reload (dev) and packed `.pak` (release).
#[derive(Debug)]
pub struct AssetServer {
    source: Box<dyn AssetSource>,
    pub embedded: EmbeddedFiles,
    /// Files that a game makes itself. One that exists goes before them.
    pub generated: BTreeMap<&'static str, Generator>,
    pub models: AssetStorage<ModelData>,
    pub images: AssetStorage<ImageData>,
    watched: Vec<(String, Files, Loaded)>,
}

impl AssetServer {
    pub fn new(source: Box<dyn AssetSource>) -> Self {
        Self {
            source,
            embedded: &[],
            generated: BTreeMap::new(),
            models: AssetStorage::new(),
            images: AssetStorage::new(),
            watched: Vec::new(),
        }
    }

    pub fn load_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        match self.brought(key) {
            Some(bytes) => Ok(bytes),
            None => self.source.read_bytes(key),
        }
    }

    /// A file that the game brings along or makes and the project does not have.
    fn brought(&self, key: &str) -> Option<Vec<u8>> {
        if self.source.has(key) {
            return None;
        }
        let embedded = self.embedded.iter().find(|(name, _)| *name == key);
        let made = || self.generated.get(key).map(|make| make());
        embedded.map(|(_, bytes)| bytes.to_vec()).or_else(made)
    }

    fn open(&self, key: &str) -> Result<AssetReader, String> {
        match self.brought(key) {
            Some(bytes) => Ok(AssetReader::from_bytes(bytes)),
            None => self.source.open(key),
        }
    }

    /// Bytes of a file whose changes are to be noticed. Whoever asks makes something of them.
    pub fn load_watched(&mut self, key: &str) -> Result<Vec<u8>, String> {
        let mut files = Vec::new();
        let bytes = self.read(key, &mut files)?;
        self.watch(key, files);
        Ok(bytes)
    }

    fn watch(&mut self, key: &str, files: Files) {
        let is_held = |loaded| matches!(loaded, Loaded::Elsewhere).then_some(());
        if self.known(key, is_held).is_none() {
            self.watched.push((key.into(), files, Loaded::Elsewhere));
        }
    }

    /// Opens a sound to be decoded while it plays. Changes of the file are noticed as well.
    pub fn open_wav(&mut self, key: &str) -> Result<WavStream, String> {
        // Taken first, so that a file that is still being written is read again.
        let files = vec![(key.to_string(), self.source.modified(key))];
        let stream = WavStream::new(self.open(key)?)?;
        self.watch(key, files);
        Ok(stream)
    }

    /// Reads a text. Changes of the file are noticed as well.
    pub fn load_text(&mut self, key: &str) -> Result<String, String> {
        let mut files = Vec::new();
        let bytes = self.read(key, &mut files)?;
        let text = String::from_utf8(bytes).map_err(|_| "it is not UTF-8")?;
        self.watched
            .retain(|(name, _, loaded)| name != key || !matches!(loaded, Loaded::Text));
        self.watched.push((key.into(), files, Loaded::Text));
        Ok(text)
    }

    fn has(&self, key: &str) -> bool {
        self.source.has(key)
            || self.embedded.iter().any(|(name, _)| *name == key)
            || self.generated.contains_key(key)
    }

    /// Names of all files, in order.
    pub fn list(&self) -> Result<Vec<String>, String> {
        let mut names = self.source.list()?;
        names.extend(self.embedded.iter().map(|(name, _)| name.to_string()));
        names.extend(self.generated.keys().map(|name| name.to_string()));
        names.sort();
        names.dedup();
        Ok(names)
    }

    /// Reads a file and remembers how old it was before that, so that one that is still being
    /// written is read again.
    fn read(&self, key: &str, files: &mut Files) -> Result<Vec<u8>, String> {
        files.push((key.to_string(), self.source.modified(key)));
        self.load_bytes(key)
    }

    fn known<T>(&self, key: &str, kind: impl Fn(Loaded) -> Option<T>) -> Option<T> {
        let mut same = self.watched.iter().filter(|(name, ..)| name == key);
        same.find_map(|(.., loaded)| kind(*loaded))
    }

    /// A mesh or a whole scene with its settings, textures and everything else it is made of.
    pub fn load_model(&mut self, key: &str) -> Result<Handle<ModelData>, String> {
        let known = self.known(key, |loaded| match loaded {
            Loaded::Model(handle) => Some(handle),
            _ => None,
        });
        if let Some(handle) = known {
            return Ok(handle);
        }
        let mut files = Vec::new();
        let bytes = self.read(key, &mut files)?;
        let name = key.to_ascii_lowercase();
        let mut model = if name.ends_with(".glb") || name.ends_with(".gltf") {
            parse_gltf(&bytes, &mut |uri| {
                let file = resolve_uri(key, uri)?;
                self.read(&file, &mut files)
            })?
        } else {
            parse_obj_model(&bytes)?
        };
        let settings = import_key(key);
        if self.has(&settings) {
            let bytes = self.read(&settings, &mut files)?;
            ImportSettings::parse(&bytes)?.apply(&mut model);
        } else {
            files.push((settings, None));
        }
        model.smooth(|mesh| mesh.normals.is_empty());
        let handle = self.models.insert(model);
        self.watched
            .push((key.into(), files, Loaded::Model(handle)));
        Ok(handle)
    }

    pub fn load_image(&mut self, key: &str) -> Result<Handle<ImageData>, String> {
        let known = self.known(key, |loaded| match loaded {
            Loaded::Image(handle) => Some(handle),
            _ => None,
        });
        if let Some(handle) = known {
            return Ok(handle);
        }
        let mut files = Vec::new();
        let image = decode_image(&self.read(key, &mut files)?)?;
        let handle = self.images.insert(image);
        self.watched
            .push((key.into(), files, Loaded::Image(handle)));
        Ok(handle)
    }

    /// Forgets every asset of which a file has changed or is gone and returns their keys. The next
    /// `load_*` reads the files again and tells what is wrong with them.
    pub fn forget_changed(&mut self) -> Vec<String> {
        let mut changed = Vec::new();
        self.watched.retain(|(key, files, loaded)| {
            let is_same = |(name, time): &(String, _)| self.source.modified(name) == *time;
            if files.iter().all(is_same) {
                return true;
            }
            match *loaded {
                Loaded::Model(handle) => drop(self.models.remove(handle)),
                Loaded::Image(handle) => drop(self.images.remove(handle)),
                Loaded::Elsewhere | Loaded::Text => {}
            }
            changed.push(key.clone());
            false
        });
        changed.sort();
        changed.dedup();
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRIANGLE: &str = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";

    fn source(files: &[(&str, &str)]) -> Box<dyn AssetSource> {
        let own = |(name, text): &(&str, &str)| (name.to_string(), text.as_bytes().to_vec());
        Box::new(Rc::new(files.iter().map(own).collect::<BTreeMap<_, _>>()))
    }

    #[test]
    fn embedded_files_give_way_to_those_of_the_project() {
        const EMBEDDED: EmbeddedFiles = &[("a.obj", b"noise"), ("b.obj", TRIANGLE.as_bytes())];
        let project = source(&[("a.obj", TRIANGLE), ("c.txt", "")]);
        let mut server = AssetServer::new(project);
        server.embedded = EMBEDDED;
        assert_eq!(server.list().unwrap(), ["a.obj", "b.obj", "c.txt"]);
        assert!(server.load_model("a.obj").is_ok());
        assert!(server.load_model("b.obj").is_ok());
        assert!(server.load_model("d.obj").is_err());
    }

    #[test]
    fn settings_beside_a_model_are_applied() {
        let settings = r#"{"version":1,"uniform_scale":2}"#;
        let files = [("a.obj", TRIANGLE), ("a.obj.import.json", settings)];
        let mut server = AssetServer::new(source(&files));
        let handle = server.load_model("a.obj").unwrap();
        let mesh = &server.models.get(handle).unwrap().parts[0].mesh;
        assert_eq!(mesh.positions[1], [2.0, 0.0, 0.0]);
        let files = [("a.obj", TRIANGLE), ("a.obj.import.json", "{}")];
        let error = AssetServer::new(source(&files)).load_model("a.obj");
        assert!(error.unwrap_err().contains("version"));
    }
}
