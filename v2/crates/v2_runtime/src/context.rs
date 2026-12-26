use std::collections::{BTreeMap, HashMap};
use std::fmt::Display;
use v2_assets::{AssetServer, AssetSource, AudioClip, FilesystemSource};
use v2_audio::register_audio_types;
use v2_ecs::{TypeRegistry, register_core_types};
use v2_physics::register_physics_types;
use v2_render::{GpuContext, MeshPool, MeshVertex};

#[derive(Debug)]
struct AssetFailure {
    message: String,
    retry: bool,
}

/// Long-lived resources shared between Edit and Play runtimes so Play starts in milliseconds.
#[derive(Debug)]
pub struct EngineContext {
    pub gpu: GpuContext,
    pub types: TypeRegistry,
    pub meshes: MeshPool,
    assets: AssetServer,
    clip_revisions: HashMap<String, u64>,
    failures: BTreeMap<String, AssetFailure>,
}

impl EngineContext {
    pub fn new_headless() -> Result<Self, String> {
        Ok(Self::with_gpu(GpuContext::new_headless()?))
    }

    pub fn with_gpu(gpu: GpuContext) -> Self {
        let mut types = TypeRegistry::new();
        register_core_types(&mut types);
        register_physics_types(&mut types);
        register_audio_types(&mut types);
        let meshes = MeshPool::with_builtins(&gpu);
        Self {
            gpu,
            types,
            meshes,
            assets: AssetServer::new(Box::new(FilesystemSource::new(crate::ASSET_DIR))),
            clip_revisions: HashMap::new(),
            failures: BTreeMap::new(),
        }
    }

    /// Switches to another project or archive, dropping everything loaded from the previous one.
    pub fn set_asset_source(&mut self, source: Box<dyn AssetSource>) {
        self.assets = AssetServer::new(source);
        self.meshes = MeshPool::with_builtins(&self.gpu);
        self.clip_revisions.clear();
        self.failures.clear();
    }

    /// First asset that could not be loaded, for display in tools.
    pub fn asset_error(&self) -> Option<&str> {
        self.failures.values().next().map(|f| f.message.as_str())
    }

    /// Picks up changed files and lets failed assets be tried again. Call at a low rate.
    pub fn poll_assets(&mut self) {
        for key in self.assets.poll_hot_reload() {
            if let Some(revision) = self.clip_revisions.get_mut(&key) {
                *revision += 1;
            } else if self.meshes.contains(&key)
                && let Err(e) = self.upload_mesh(&key)
            {
                self.fail(&key, e);
            }
        }
        // A failure nobody asked for since the previous poll is no longer relevant.
        self.failures.retain(|_, f| !f.retry);
        for failure in self.failures.values_mut() {
            failure.retry = true;
        }
    }

    pub(crate) fn ensure_mesh(&mut self, key: &str) {
        if key.is_empty() || self.meshes.contains(key) || self.is_blocked(key) {
            return;
        }
        match self.upload_mesh(key) {
            Ok(()) => {
                self.failures.remove(key);
            }
            Err(e) => self.fail(key, e),
        }
    }

    /// Loads a clip if needed and returns its revision, which grows on every hot reload.
    pub(crate) fn ensure_clip(&mut self, key: &str) -> Option<u64> {
        if let Some(&revision) = self.clip_revisions.get(key) {
            return Some(revision);
        }
        if key.is_empty() || self.is_blocked(key) {
            return None;
        }
        match self.assets.load_wav(key) {
            Ok(_) => {
                self.failures.remove(key);
                self.clip_revisions.insert(key.to_string(), 1);
                Some(1)
            }
            Err(e) => {
                self.fail(key, e);
                None
            }
        }
    }

    pub(crate) fn clip(&mut self, key: &str) -> Option<AudioClip> {
        let handle = self.assets.load_wav(key).ok()?;
        self.assets.clips.get(handle).cloned()
    }

    fn upload_mesh(&mut self, key: &str) -> Result<(), String> {
        let handle = self.assets.load_obj(key)?;
        let data = self.assets.meshes.get(handle).ok_or("stale mesh handle")?;
        let vertices: Vec<MeshVertex> = data
            .positions
            .iter()
            .zip(&data.normals)
            .map(|(&pos, &normal)| MeshVertex { pos, normal })
            .collect();
        self.meshes.upload(&self.gpu, key, &vertices, &data.indices);
        Ok(())
    }

    fn is_blocked(&self, key: &str) -> bool {
        self.failures.get(key).is_some_and(|f| !f.retry)
    }

    fn fail(&mut self, key: &str, error: impl Display) {
        let message = format!("asset `{key}`: {error}");
        if self.failures.get(key).is_none_or(|f| f.message != message) {
            eprintln!("{message}");
        }
        let retry = false;
        self.failures
            .insert(key.to_string(), AssetFailure { message, retry });
    }
}
