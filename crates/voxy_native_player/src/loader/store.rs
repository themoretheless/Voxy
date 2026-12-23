//! Resources that outlive the scene which first asked for them.
//!
//! Every entry remembers the source files it was decoded from. It is handed
//! out again only while all of them still carry the same change stamp, so an
//! edited project file reloads at the next scene exactly as before.
use std::{
    cell::RefCell,
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use voxy_assets::{AssetId, AssetSourceProvider, SourceStamp};

/// Decoded or uploaded bytes kept for scenes that are not on screen.
pub(crate) const IDLE_BYTES: u64 = 128 * 1024 * 1024;

/// The read operations shared by a plain provider and a recording one.
pub(crate) trait ReadSource {
    fn read(&self, id: &AssetId, limit: usize) -> Result<Vec<u8>, String>;
    fn read_optional(&self, id: &AssetId, limit: usize) -> Result<Option<Vec<u8>>, String>;
}

impl ReadSource for AssetSourceProvider {
    fn read(&self, id: &AssetId, limit: usize) -> Result<Vec<u8>, String> {
        Self::read(self, id, limit)
    }
    fn read_optional(&self, id: &AssetId, limit: usize) -> Result<Option<Vec<u8>>, String> {
        Self::read_optional(self, id, limit)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Input {
    id: AssetId,
    limit: usize,
    /// `None` when an optional source was absent.
    stamp: Option<SourceStamp>,
}

/// Every source one resource was built from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Inputs {
    sources: Vec<Input>,
    bytes: u64,
}

impl voxy_presentation::Provenance for Inputs {
    type Project = AssetSourceProvider;
    fn current(&self, provider: &AssetSourceProvider) -> bool {
        self.sources
            .iter()
            .all(|input| stamp(provider, &input.id, input.limit).is_ok_and(|s| s == input.stamp))
    }
}

impl Inputs {
    /// Encoded bytes read while building the resource.
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }
}

fn stamp(
    provider: &AssetSourceProvider,
    id: &AssetId,
    limit: usize,
) -> Result<Option<SourceStamp>, String> {
    match provider {
        AssetSourceProvider::Directory(files) => files.source_stamp(id, limit),
        // A package never changes, and reports an absent entry as an error.
        AssetSourceProvider::Package(_) => Ok(provider.source_stamp(id, limit).ok().flatten()),
    }
}

/// Reads through to the provider and records what was read. The stamp is taken
/// before the bytes: an edit in between invalidates the entry, never hides.
#[derive(Debug)]
pub(crate) struct Recorder<'a> {
    provider: &'a AssetSourceProvider,
    inputs: RefCell<Inputs>,
}

impl<'a> Recorder<'a> {
    pub(crate) fn new(provider: &'a AssetSourceProvider) -> Self {
        Self {
            provider,
            inputs: RefCell::default(),
        }
    }
    pub(crate) fn finish(self) -> Inputs {
        self.inputs.into_inner()
    }
    fn record(&self, id: &AssetId, limit: usize) -> Result<(), String> {
        let stamp = stamp(self.provider, id, limit)?;
        self.inputs.borrow_mut().sources.push(Input {
            id: id.clone(),
            limit,
            stamp,
        });
        Ok(())
    }
}

impl ReadSource for Recorder<'_> {
    fn read(&self, id: &AssetId, limit: usize) -> Result<Vec<u8>, String> {
        self.record(id, limit)?;
        let raw = self.provider.read(id, limit)?;
        self.inputs.borrow_mut().bytes += raw.len() as u64;
        Ok(raw)
    }
    fn read_optional(&self, id: &AssetId, limit: usize) -> Result<Option<Vec<u8>>, String> {
        self.record(id, limit)?;
        let raw = self.provider.read_optional(id, limit)?;
        self.inputs.borrow_mut().bytes += raw.as_ref().map_or(0, |raw| raw.len() as u64);
        Ok(raw)
    }
}

/// Resources kept while the project files they came from are unchanged.
pub(crate) type Cache<K, V> = voxy_presentation::SceneCache<K, V, Inputs>;

/// What a scene's model reference decodes to for simulation.
#[derive(Clone, Debug)]
pub(crate) enum DecodedModel {
    /// Plain static glTF. Only the renderer needs its geometry.
    Static,
    StaticLod(Arc<super::lod::StaticLodAsset>),
    Skin(Arc<super::models::Skin>),
}

impl DecodedModel {
    /// Estimated memory: decoded images exactly, geometry and animation as
    /// twice the encoded buffers they came from.
    pub(super) fn retained_bytes(&self, inputs: &Inputs) -> u64 {
        let pixels = match self {
            Self::Static => return 0,
            Self::StaticLod(asset) => asset.pixel_bytes(),
            Self::Skin(skin) => skin.pixel_bytes(),
        };
        pixels as u64 + inputs.bytes() * 2
    }
}

/// Asset, optional import recipe and output rate.
type ClipKey = (AssetId, Option<String>, u32);

/// CPU side of the store. It moves from one scene's runtime to the next.
/// Cloning shares the decoded resources.
#[derive(Clone, Debug, Default)]
pub(crate) struct ResourceStore {
    pub(super) models: Cache<AssetId, DecodedModel>,
    /// Node count of each static glTF whose parts a scene selects.
    pub(super) hierarchies: Cache<AssetId, usize>,
    clips: Cache<ClipKey, voxy_audio::Clip>,
    package_keys: BTreeMap<String, [u8; 32]>,
    /// Set while a worker owns this copy: stop at the next resource.
    pub(crate) cancelled: Option<Arc<AtomicBool>>,
}

impl ResourceStore {
    /// Fails once the scene being prepared is no longer wanted.
    pub(crate) fn check(&self) -> Result<(), String> {
        let cancelled = self.cancelled.as_ref();
        if cancelled.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            return Err("scene preparation cancelled".into());
        }
        Ok(())
    }

    /// A copy for the same project read again: whole scenes are checked anew.
    pub(crate) fn reopened(&self) -> Self {
        Self {
            package_keys: BTreeMap::new(),
            cancelled: None,
            ..self.clone()
        }
    }

    pub(crate) fn begin_scene(&mut self) {
        self.models.begin_scene();
        self.hierarchies.begin_scene();
        self.clips.begin_scene();
    }

    pub(crate) fn trim(&mut self) {
        self.models.trim(IDLE_BYTES);
        self.hierarchies.trim(IDLE_BYTES);
        self.clips.trim(IDLE_BYTES);
    }

    /// Adopt what a worker decoded for one scene on its copy of this store.
    pub(crate) fn absorb(&mut self, used: Self) {
        self.models.absorb(used.models);
        self.hierarchies.absorb(used.hierarchies);
        self.clips.absorb(used.clips);
        self.package_keys.extend(used.package_keys);
        self.trim();
    }

    /// The part the current scene was built from.
    pub(crate) fn used(&self) -> Self {
        Self {
            models: self.models.used(),
            hierarchies: self.hierarchies.used(),
            clips: self.clips.used(),
            package_keys: self.package_keys.clone(),
            cancelled: None,
        }
    }

    /// Start a scene that was built from `used`. The store then shares its
    /// resources with that scene even if they were trimmed meanwhile.
    pub(crate) fn enter(&mut self, used: Self) {
        self.models.enter(used.models);
        self.hierarchies.enter(used.hierarchies);
        self.clips.enter(used.clips);
    }

    /// Bytes that ready scenes keep alive beyond the running one.
    pub(crate) fn pinned<'a>(&self, scenes: impl Iterator<Item = &'a Self> + Clone) -> u64 {
        self.models.pinned(scenes.clone().map(|s| &s.models))
            + self.clips.pinned(scenes.map(|s| &s.clips))
    }

    #[cfg(test)]
    pub(crate) fn decoded_clips(&self) -> Vec<voxy_audio::Clip> {
        self.clips.values().cloned().collect()
    }

    pub(crate) fn bytes(&self) -> u64 {
        self.models.bytes() + self.hierarchies.bytes() + self.clips.bytes()
    }

    /// The save-slot identity of a scene. A package is immutable, so its
    /// identity is computed once. Directory projects are hashed every time.
    pub(crate) fn project_key(
        &mut self,
        provider: &AssetSourceProvider,
        scene: &str,
        compute: impl FnOnce() -> Result<[u8; 32], String>,
    ) -> Result<[u8; 32], String> {
        let packaged = matches!(provider, AssetSourceProvider::Package(_));
        if packaged && let Some(key) = self.package_keys.get(scene) {
            return Ok(*key);
        }
        let key = compute()?;
        if packaged {
            self.package_keys.insert(scene.to_owned(), key);
        }
        Ok(key)
    }

    pub(crate) fn scene_clips(
        &mut self,
        provider: &AssetSourceProvider,
        assets: &voxy_assets::AssetLocations,
        scene: &voxy_scene::SceneGraph,
        rate: u32,
    ) -> Result<BTreeMap<String, voxy_audio::Clip>, String> {
        voxy_gameplay::load_scene_clips_with(scene, |id, recipe| {
            let key = (id.clone(), recipe.map(str::to_owned), rate);
            if let Some(clip) = self.clips.get(&key, provider) {
                return Ok(clip.clone());
            }
            if let Some(flag) = &self.cancelled
                && flag.load(Ordering::Relaxed)
            {
                return Err("scene preparation cancelled".into());
            }
            let source = Recorder::new(provider);
            let clip = voxy_gameplay::load_clip(assets, id, recipe, rate, |id, limit| {
                source.read(id, limit)
            })?;
            let bytes = clip.frame_count() as u64 * size_of::<[f32; 2]>() as u64;
            self.clips.insert(key, clip.clone(), source.finish(), bytes);
            Ok(clip)
        })
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
