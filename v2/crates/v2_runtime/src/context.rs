use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use v2_assets::{AssetServer, AssetSource, AudioClip, FilesystemSource};
use v2_audio::register_audio_types;
use v2_ecs::{TypeRegistry, register_core_types};
use v2_physics::{TriMesh, register_physics_types};
use v2_render::{GpuContext, MeshPool, MeshVertex, builtin_mesh};

#[derive(Debug)]
struct AssetFailure {
    message: String,
    /// How often the files have been checked since somebody needed this one.
    checks: u32,
}

/// Long-lived resources shared between Edit and Play runtimes so Play starts in milliseconds.
#[derive(Debug)]
pub struct EngineContext {
    pub gpu: GpuContext,
    pub types: TypeRegistry,
    pub meshes: MeshPool,
    /// What mesh colliders use, shared by all objects with the same mesh.
    solids: HashMap<String, Arc<TriMesh>>,
    assets: AssetServer,
    /// Shared with the mixers of all games that play them.
    clips: HashMap<String, Arc<AudioClip>>,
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
            solids: HashMap::new(),
            assets: AssetServer::new(Box::new(FilesystemSource::new(crate::ASSET_DIR))),
            clips: HashMap::new(),
            failures: BTreeMap::new(),
        }
    }

    /// Switches to another project or archive, dropping everything loaded from the previous one.
    pub fn set_asset_source(&mut self, source: Box<dyn AssetSource>) {
        self.assets = AssetServer::new(source);
        self.meshes = MeshPool::with_builtins(&self.gpu);
        self.solids.clear();
        self.clips.clear();
        self.failures.clear();
    }

    /// First asset in use that could not be loaded, for display in tools.
    pub fn asset_error(&self) -> Option<&str> {
        let mut used = self.failures.values().filter(|f| f.checks < 2);
        used.next().map(|f| f.message.as_str())
    }

    /// Picks up changed files and lets failed assets be tried again. Call at a low rate.
    pub fn poll_assets(&mut self) {
        for key in self.assets.forget_changed() {
            if self.clips.contains_key(&key) {
                self.load_clip(&key);
            }
            if self.meshes.contains(&key) {
                self.load_mesh(&key);
            }
            if self.solids.contains_key(&key) {
                self.load_solid(&key);
            }
        }
        for failure in self.failures.values_mut() {
            failure.checks += 1;
        }
    }

    /// Whether to read a file: nothing is known of it yet, or it was of no use the last time.
    /// What a changed file replaces stays in use until the file is good again.
    fn is_wanted(&self, problem: &str, is_known: bool) -> bool {
        let failure = self.failures.get(problem);
        failure.map_or(!is_known, |f| f.checks > 0)
    }

    pub(crate) fn ensure_mesh(&mut self, key: &str) {
        if !key.is_empty() && self.is_wanted(key, self.meshes.contains(key)) {
            self.load_mesh(key);
            self.renew_other_use(key, key, &solid_key(key));
        }
    }

    /// Geometry for a mesh collider, loaded if needed.
    pub(crate) fn solid(&mut self, key: &str) -> Option<Arc<TriMesh>> {
        let is_known = self.solids.contains_key(key);
        let wanted = match self.failures.is_empty() {
            true => !is_known,
            false => self.is_wanted(&solid_key(key), is_known),
        };
        if wanted && !key.is_empty() {
            self.load_solid(key);
            self.renew_other_use(key, &solid_key(key), key);
        }
        self.solids.get(key).cloned()
    }

    /// After a repair only the use that asks for a file reads it. When the other one asks, the file
    /// may be broken again, and what it had before would be older than the last good version.
    fn renew_other_use(&mut self, key: &str, used: &str, other: &str) {
        if self.failures.contains_key(used) {
            return;
        }
        let Some(checks) = self.failures.get(other).map(|f| f.checks) else {
            return;
        };
        if other == key {
            self.load_mesh(key);
        } else {
            self.load_solid(key);
        }
        // Nobody has asked for it, so what is still wrong with it is no news.
        if let Some(failure) = self.failures.get_mut(other) {
            failure.checks = checks;
        }
    }

    fn load_solid(&mut self, key: &str) {
        let mesh = match builtin_mesh(key) {
            Some((vertices, indices)) => {
                let points: Vec<_> = vertices.iter().map(|v| v.pos).collect();
                TriMesh::new(&points, &indices)
            }
            None => self.assets.load_obj(key).and_then(|handle| {
                let data = self.assets.meshes.get(handle).ok_or("stale mesh handle")?;
                TriMesh::new(&data.positions, &data.indices)
            }),
        };
        let mesh = mesh.map(|mesh| {
            self.solids.insert(key.to_string(), Arc::new(mesh));
        });
        self.note(&solid_key(key), mesh);
    }

    /// The last good version of a sound, loaded if needed.
    pub(crate) fn clip(&mut self, key: &str) -> Option<Arc<AudioClip>> {
        if !key.is_empty() && self.is_wanted(key, self.clips.contains_key(key)) {
            self.load_clip(key);
        }
        self.clips.get(key).cloned()
    }

    fn load_clip(&mut self, key: &str) {
        let clip = self.assets.load_wav(key).and_then(|handle| {
            let clip = self.assets.clips.get(handle).ok_or("stale clip handle")?;
            self.clips.insert(key.to_string(), Arc::new(clip.clone()));
            Ok(())
        });
        self.note(key, clip);
    }

    fn load_mesh(&mut self, key: &str) {
        let data = self.assets.load_obj(key).and_then(|handle| {
            let data = self.assets.meshes.get(handle);
            data.ok_or_else(|| "stale mesh handle".to_string())
        });
        let mesh = data.map(|data| {
            let corners = data.positions.iter().zip(&data.normals);
            let vertices: Vec<_> = corners
                .map(|(&pos, &normal)| MeshVertex { pos, normal })
                .collect();
            self.meshes.upload(&self.gpu, key, &vertices, &data.indices);
        });
        self.note(key, mesh);
    }

    /// Remembers what is wrong with an asset, or that nothing is any more.
    fn note(&mut self, problem: &str, result: Result<(), String>) {
        let Err(e) = result else {
            self.failures.remove(problem);
            return;
        };
        let message = format!("asset `{problem}`: {e}");
        let known = self.failures.get(problem);
        if known.is_none_or(|f| f.message != message) {
            eprintln!("{message}");
        }
        let failure = AssetFailure { message, checks: 0 };
        self.failures.insert(problem.to_string(), failure);
    }
}

/// A file can be good enough to be drawn and still have nothing to collide with.
fn solid_key(key: &str) -> String {
    format!("{key} (collider)")
}
