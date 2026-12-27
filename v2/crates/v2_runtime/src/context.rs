use crate::skins::{Rigs, make_rig};
use crate::{GameKey, GamePlugin, InputAction, SceneDocument, SlotStore, Terrain, VoxelEdit};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use v2_animation::register_animation_types;
use v2_assets::{
    AssetServer, AssetSource, FilesystemSource, Handle, ImageData, ModelData, split_node,
};
use v2_audio::{Sound, register_audio_types};
use v2_ecs::{TypeRegistry, register_core_types};
use v2_physics::{TriMesh, register_physics_types};
use v2_render::{GpuContext, GpuTexture, MeshPool, builtin_mesh};
use v2_ui::game::register_ui_types;
use v2_ui::locale::Translations;
use v2_ui::text::Fonts;

/// Seconds from which on a sound is read while it plays: always, and if its source wants it.
const STREAMED: f32 = 10.0;
const STREAMED_ON_REQUEST: f32 = 1.0;

#[derive(Debug)]
pub(crate) struct AssetFailure {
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
    /// Scenes that are not read from the assets, by name: the first one of a packed game and, in
    /// the editor, the one that is being edited. Without a `MAIN_SCENE` the game builds it.
    pub scenes: BTreeMap<String, SceneDocument>,
    /// What mesh colliders use, shared by all objects with the same mesh.
    solids: HashMap<String, Arc<TriMesh>>,
    /// The version of each model file that everything in `meshes` or `solids` was made of.
    drawn: HashMap<String, Handle<ModelData>>,
    collided: HashMap<String, Handle<ModelData>>,
    pub(crate) assets: AssetServer,
    /// Shared with the mixers of all games that play them.
    clips: HashMap<String, Sound>,
    pub(crate) failures: BTreeMap<String, AssetFailure>,
    pub fonts: Fonts,
    /// Tables of translations.
    pub words: Translations,
    /// Language of the player's system. Only a window asks for it, so that tools and tests see the
    /// same everywhere.
    pub language: Option<String>,
    /// Which saves belong here.
    pub game: GameKey,
    /// Where the game keeps them. Without a store it cannot.
    pub slots: Option<SlotStore>,
    pub(crate) rigs: Rigs,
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
        register_ui_types(&mut types);
        register_animation_types(&mut types);
        types.register::<InputAction>();
        types.register::<Terrain>();
        types.register::<VoxelEdit>();
        let meshes = MeshPool::with_builtins(&gpu);
        Self {
            gpu,
            types,
            meshes,
            scenes: BTreeMap::new(),
            solids: HashMap::new(),
            drawn: HashMap::new(),
            collided: HashMap::new(),
            assets: AssetServer::new(Box::new(FilesystemSource::new(crate::ASSET_DIR))),
            clips: HashMap::new(),
            failures: BTreeMap::new(),
            fonts: Fonts::default(),
            words: Translations::default(),
            language: None,
            game: GameKey::default(),
            slots: None,
            rigs: Rigs::default(),
        }
    }

    /// Makes the types and files of a game known.
    pub fn register_game(&mut self, plugin: &mut dyn GamePlugin) {
        self.game = GameKey::new(plugin.name(), "code");
        plugin.register_types(&mut self.types);
        self.assets.embedded = plugin.assets();
        self.assets.generated = plugin.generated_assets().into_iter().collect();
    }

    /// Switches to another project or archive, dropping everything loaded from the previous one.
    pub fn set_asset_source(&mut self, source: Box<dyn AssetSource>) {
        let old = std::mem::replace(&mut self.assets, AssetServer::new(source));
        self.assets.embedded = old.embedded;
        self.assets.generated = old.generated;
        self.meshes = MeshPool::with_builtins(&self.gpu);
        self.scenes.clear();
        self.solids.clear();
        self.drawn.clear();
        self.collided.clear();
        self.clips.clear();
        self.failures.clear();
        self.fonts.clear();
        self.words.clear();
        self.rigs = Rigs::default();
    }

    /// Text of an asset as it is now.
    pub fn read_text(&self, key: &str) -> Result<String, String> {
        let bytes = self.read_asset(key)?;
        String::from_utf8(bytes).map_err(|_| format!("`{key}` is not UTF-8"))
    }

    /// Names of all files that components can mean.
    pub fn list_assets(&self) -> Result<Vec<String>, String> {
        self.assets.list()
    }

    pub fn read_asset(&self, key: &str) -> Result<Vec<u8>, String> {
        self.assets.load_bytes(key)
    }

    /// The model of a file, for tools that take it apart.
    pub fn model(&mut self, file: &str) -> Result<&ModelData, String> {
        let handle = self.assets.load_model(file)?;
        let model = self.assets.models.get(handle);
        model.ok_or_else(|| "stale model handle".into())
    }

    /// First asset in use that could not be loaded, for display in tools.
    pub fn asset_error(&self) -> Option<&str> {
        let mut used = self.failures.values().filter(|f| f.checks < 2);
        used.next().map(|f| f.message.as_str())
    }

    /// Picks up changed files and lets failed assets be tried again. Call at a low rate.
    pub fn poll_assets(&mut self) {
        for key in self.assets.forget_changed() {
            if let Some(clip) = self.clips.get(&key) {
                self.load_clip(&key, matches!(clip, Sound::Streamed(_)));
            }
            if self.meshes.texture(&key).is_some() {
                self.load_texture(&key);
            }
            if self.fonts.has(&key) {
                self.load_font(&key);
            }
            if self.words.get(&key).is_some() {
                self.load_table(&key);
            }
            if self.drawn.contains_key(&key) {
                self.load_mesh(&key, None);
            }
            if self.rigs.has_graph(&key) {
                self.load_graph(&key);
            }
            if self.rigs.has_map(&key) {
                self.load_map(&key);
            }
            if self.collided.contains_key(&key) {
                self.load_solid(&key, None);
            }
        }
        for failure in self.failures.values_mut() {
            failure.checks += 1;
        }
    }

    /// Whether to read a file: nothing is known of it yet, or it was of no use the last time.
    /// What a changed file replaces stays in use until the file is good again.
    pub(crate) fn is_wanted(&self, problem: &str, is_known: bool) -> bool {
        let failure = self.failures.get(problem);
        failure.map_or(!is_known, |f| f.checks > 0)
    }

    /// The same for something in a file, which may be missing although the file is good.
    fn is_part_wanted(&self, file: &str, part: &str, is_known: bool) -> bool {
        match self.failures.get(file) {
            Some(failure) => failure.checks > 0,
            None => self.is_wanted(part, is_known),
        }
    }

    pub(crate) fn ensure_mesh(&mut self, key: &str) {
        let (file, _) = split_node(key);
        if !key.is_empty() && self.is_part_wanted(file, key, self.meshes.contains(key)) {
            self.load_mesh(file, Some(key));
            self.renew_other_use(key, file, &solid_key(file));
        }
    }

    pub(crate) fn ensure_texture(&mut self, key: &str) {
        if !key.is_empty() && self.is_wanted(key, self.meshes.texture(key).is_some()) {
            self.load_texture(key);
        }
    }

    /// Geometry for a mesh collider, loaded if needed.
    pub(crate) fn solid(&mut self, key: &str) -> Option<Arc<TriMesh>> {
        let is_known = self.solids.contains_key(key);
        let (file, _) = split_node(key);
        let wanted = match self.failures.is_empty() {
            true => !is_known,
            false => self.is_part_wanted(&solid_key(file), &solid_key(key), is_known),
        };
        if wanted && !key.is_empty() {
            self.load_solid(file, Some(key));
            self.renew_other_use(key, &solid_key(file), file);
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
        let (file, _) = split_node(key);
        if other == file {
            self.load_mesh(file, Some(key));
        } else {
            self.load_solid(file, Some(key));
        }
        // Nobody has asked for it, so what is still wrong with it is no news.
        if let Some(failure) = self.failures.get_mut(other) {
            failure.checks = checks;
        }
    }

    /// Makes the solid `wanted` of a file, and all others again if the file has changed.
    fn load_solid(&mut self, file: &str, wanted: Option<&str>) {
        if let Some((vertices, indices)) = builtin_mesh(file) {
            let points: Vec<_> = vertices.iter().map(|v| v.pos).collect();
            let solid = TriMesh::new(&points, &indices);
            self.keep_solid(file, solid);
            return;
        }
        let handle = match self.assets.load_model(file) {
            Ok(handle) => handle,
            Err(e) => return self.note(&solid_key(file), Err(e)),
        };
        let mut keys: Vec<_> = wanted.map(str::to_string).into_iter().collect();
        if self.collided.insert(file.into(), handle) != Some(handle) {
            let known = self.solids.keys().filter(|k| split_node(k).0 == file);
            keys.extend(known.cloned());
        }
        if !keys.iter().any(|key| key == file) {
            self.note(&solid_key(file), Ok(()));
        }
        for key in keys {
            let model = self.assets.models.get(handle).ok_or("stale model handle");
            let solid = model.map_err(String::from).and_then(|model| {
                let (points, indices) = model.triangles(split_node(&key).1)?;
                TriMesh::new(&points, &indices)
            });
            self.keep_solid(&key, solid);
        }
    }

    fn keep_solid(&mut self, key: &str, solid: Result<TriMesh, String>) {
        let solid = solid.map(|solid| {
            self.solids.insert(key.to_string(), Arc::new(solid));
        });
        self.note(&solid_key(key), solid);
    }

    /// The last good version of a sound, loaded if needed. `stream` asks for one that is read while
    /// it plays.
    pub(crate) fn clip(&mut self, key: &str, stream: bool) -> Option<Sound> {
        let clip = self.clips.get(key);
        let is_whole = clip.is_some_and(|c| c.is_loaded() && c.seconds() > STREAMED_ON_REQUEST);
        let is_right = clip.is_some() && !(stream && is_whole);
        if !key.is_empty() && self.is_wanted(key, is_right) {
            self.load_clip(key, stream);
        }
        self.clips.get(key).cloned()
    }

    fn load_clip(&mut self, key: &str, stream: bool) {
        let limit = if stream {
            STREAMED_ON_REQUEST
        } else {
            STREAMED
        };
        let clip = self.assets.open_wav(key).and_then(|file| {
            let clip = match file.header.seconds() > limit {
                true => file.into(),
                false => file.load()?.into(),
            };
            self.clips.insert(key.to_string(), clip);
            Ok(())
        });
        self.note(key, clip);
    }

    /// Uploads the mesh `wanted` of a file, and all others again if the file has changed.
    pub(crate) fn load_mesh(&mut self, file: &str, wanted: Option<&str>) {
        let handle = match self.assets.load_model(file) {
            Ok(handle) => handle,
            Err(e) => return self.note(file, Err(e)),
        };
        self.note(file, Ok(()));
        let Some(model) = self.assets.models.get(handle) else {
            return;
        };
        let mut names: Vec<_> = wanted.map(str::to_string).into_iter().collect();
        let picture = |i: usize| format!("{file} (picture {i})");
        let is_changed = self.drawn.insert(file.into(), handle) != Some(handle);
        let rig = is_changed.then(|| make_rig(model));
        if is_changed {
            names.extend(self.meshes.names_of(file));
            for (i, image) in model.images.iter().enumerate() {
                let texture = Arc::new(GpuTexture::new(&self.gpu, image));
                self.meshes.insert_texture(&picture(i), texture);
            }
            for note in &model.notes {
                eprintln!("asset `{file}`: {note}");
            }
        }
        names.sort();
        names.dedup();
        let textures = (0..model.images.len()).filter_map(|i| self.meshes.texture(&picture(i)));
        let textures: Vec<_> = textures.cloned().collect();
        let done = self
            .meshes
            .upload_model(&self.gpu, model, &textures, &names, is_changed);
        for (name, result) in done {
            self.note(&name, result);
        }
        if let Some(rig) = rig {
            self.keep_rig(file, rig);
        }
    }

    fn load_texture(&mut self, key: &str) {
        let texture = self.assets.load_image(key).and_then(|handle| {
            let image: Option<&ImageData> = self.assets.images.get(handle);
            let texture = GpuTexture::new(&self.gpu, image.ok_or("stale image handle")?);
            self.meshes.insert_texture(key, Arc::new(texture));
            Ok(())
        });
        self.note(key, texture);
    }

    /// Remembers what is wrong with an asset, or that nothing is any more.
    pub(crate) fn note(&mut self, problem: &str, result: Result<(), String>) {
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
