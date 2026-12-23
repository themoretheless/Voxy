//! Standalone component codecs, `.voxy`/`.voxypkg` project loading, and import sidecars
//! for the editor-free `voxy_player` executable.

#[path = "loader/lod.rs"]
pub(crate) mod lod;
#[path = "loader/models.rs"]
pub(crate) mod models;
#[path = "loader/store.rs"]
pub(crate) mod store;
use std::path::{Path, PathBuf};
use voxy_assets::{
    AssetId, AssetLocations, AssetSourceProvider, FileInputs, PROJECT_PACKAGE_LIMITS,
    ProjectDescriptor, SourcePath,
};
use voxy_gameplay::{FootBinding, ModelFootPlacement};
pub use voxy_model::ModelImportConfig as StandaloneModelImport;
use voxy_model::{ModelAnimation, ModelRetarget};
use voxy_player::InMemoryPackagedProject;
use voxy_render::OrbitView;
use voxy_scene::{ComponentRegistry, LoadedScene, PrefabLimits, PrefabSceneDocument};

pub const MAX_DOC_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 65_536;
pub const MAX_MANIFEST_ENTRIES: usize = 128;
pub const SCENE_CAPACITY: usize = 4096;

pub use voxy_scene::{DirectionalLight as StandaloneLight, SceneMaterial as StandaloneMaterial};

pub use voxy_render::{
    DirectionalShadowCamera as StandaloneShadow, OpaqueShadowCaster as StandaloneShadowCaster,
};

pub use voxy_model_runtime::{
    ModelLocomotion as StandaloneLocomotion, ModelPart as StandaloneModelPart,
};

pub fn build_player_registry() -> Result<ComponentRegistry, String> {
    let _ = std::mem::size_of::<FootBinding>();
    let mut registry = ComponentRegistry::default();
    registry
        .register::<String>("editor.model.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<StandaloneModelPart>("editor.model-part.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<ModelAnimation>("editor.model-animation.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<voxy_model::ModelAnimationGraph>(voxy_model::ModelAnimationGraph::CODEC)
        .map_err(|e| e.to_string())?;
    registry
        .register::<StandaloneLocomotion>("editor.model-locomotion.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<ModelFootPlacement>("editor.foot-placement.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<ModelRetarget>("editor.model-retarget.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<StandaloneMaterial>("editor.material.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<StandaloneLight>("editor.light.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<StandaloneShadow>("editor.directional-shadow.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<StandaloneShadowCaster>("editor.opaque-shadow-caster.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<voxy_scene::FogVolume>("scene.fog.v1")
        .map_err(|e| e.to_string())?;
    registry
        .register::<OrbitView>("editor.camera.v1")
        .map_err(|e| e.to_string())?;
    voxy_gameplay::register_components(&mut registry).map_err(|e| e.to_string())?;
    Ok(registry)
}

#[derive(Debug)]
pub struct LoadedPlayerProject {
    pub descriptor: ProjectDescriptor,
    pub assets: AssetLocations,
    pub provider: AssetSourceProvider,
    pub packaged: Option<std::sync::Arc<InMemoryPackagedProject>>,
    pub active_scene_path: String,
    pub loaded: LoadedScene,
}

impl LoadedPlayerProject {
    pub fn open(path: &Path, registry: &ComponentRegistry) -> Result<Self, String> {
        let resolved = resolve_launch_path(path)?;
        let ext = resolved
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "voxypkg" || ext == "vpak" {
            Self::open_package(&resolved, registry)
        } else {
            Self::open_directory_project(&resolved, registry)
        }
    }

    fn open_package(path: &Path, registry: &ComponentRegistry) -> Result<Self, String> {
        // The package document serializes entry payloads as decimal JSON arrays, so it is
        // several times larger than the payload it carries. Read it with the same document
        // budget the editor launcher and `ResourcePackage::from_bytes` enforce.
        let bytes = read_bounded_file(path, PROJECT_PACKAGE_LIMITS.max_document_bytes)?;
        Self::from_vpak_bytes(&bytes, registry)
    }

    /// Read a bounded, self-contained game without writing temporary source files.
    pub fn from_vpak_bytes(bytes: &[u8], registry: &ComponentRegistry) -> Result<Self, String> {
        if bytes.len() > PROJECT_PACKAGE_LIMITS.max_document_bytes {
            return Err("game package exceeds document budget".into());
        }
        let packaged = InMemoryPackagedProject::from_vpak_bytes(bytes, registry)?;
        let descriptor = packaged.descriptor.clone();
        let assets = packaged.assets.clone();
        let provider = packaged.provider.clone();
        let active_scene_path = descriptor.startup_scene.to_string_lossy().into_owned();
        let loaded = packaged
            .document
            .load(registry, SCENE_CAPACITY)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            descriptor,
            assets,
            provider,
            packaged: Some(packaged.into()),
            active_scene_path,
            loaded,
        })
    }

    fn open_directory_project(
        descriptor_path: &Path,
        registry: &ComponentRegistry,
    ) -> Result<Self, String> {
        let root = descriptor_path
            .parent()
            .ok_or_else(|| "project.voxy has no parent directory".to_owned())?;
        let files = FileInputs::new(root).map_err(|e| format!("project root: {e}"))?;
        let provider = AssetSourceProvider::from_files(files);
        let desc_name = descriptor_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| "non-UTF-8 project filename".to_owned())?;
        let desc_bytes = provider.read(&AssetId(desc_name.to_owned()), MAX_DOC_BYTES)?;
        let desc_text =
            std::str::from_utf8(&desc_bytes).map_err(|e| format!("project UTF-8: {e}"))?;
        let (descriptor, _) = ProjectDescriptor::parse_migrated(desc_text)?;
        let manifest_src = to_source_path(&descriptor.asset_manifest)?;
        let manifest_bytes = provider.read(&manifest_src.observation_id(), MAX_MANIFEST_BYTES)?;
        let manifest_text =
            std::str::from_utf8(&manifest_bytes).map_err(|e| format!("manifest UTF-8: {e}"))?;
        let assets = AssetLocations::from_json(
            manifest_text,
            MAX_MANIFEST_ENTRIES,
            MAX_MANIFEST_BYTES,
            MAX_MANIFEST_BYTES,
        )
        .map_err(|e| e.to_string())?;
        let startup_src = to_source_path(&descriptor.startup_scene)?;
        let loaded = load_scene_from_provider(&provider, &assets, &startup_src, registry)?;
        Ok(Self {
            active_scene_path: startup_src.as_str().to_owned(),
            descriptor,
            assets,
            provider,
            packaged: None,
            loaded,
        })
    }

    pub fn load_scene(
        &self,
        scene_rel: &str,
        registry: &ComponentRegistry,
    ) -> Result<LoadedScene, String> {
        load_scene(
            self.packaged.as_deref(),
            &self.provider,
            &self.assets,
            scene_rel,
            registry,
        )
    }

    /// Everything but the running scene.
    pub(crate) fn source(&self) -> ProjectSource {
        ProjectSource {
            descriptor: self.descriptor.clone(),
            assets: self.assets.clone(),
            provider: self.provider.clone(),
            packaged: self.packaged.clone(),
        }
    }
}

/// A project without a scene. Another thread may open scenes from it.
#[derive(Clone, Debug)]
pub(crate) struct ProjectSource {
    descriptor: ProjectDescriptor,
    assets: AssetLocations,
    provider: AssetSourceProvider,
    pub(crate) packaged: Option<std::sync::Arc<InMemoryPackagedProject>>,
}

impl ProjectSource {
    pub(crate) fn open(
        &self,
        scene_rel: &str,
        registry: &ComponentRegistry,
    ) -> Result<LoadedPlayerProject, String> {
        let loaded = load_scene(
            self.packaged.as_deref(),
            &self.provider,
            &self.assets,
            scene_rel,
            registry,
        )?;
        let source = self.clone();
        Ok(LoadedPlayerProject {
            descriptor: source.descriptor,
            assets: source.assets,
            provider: source.provider,
            packaged: source.packaged,
            active_scene_path: scene_rel.to_owned(),
            loaded,
        })
    }
}

fn load_scene(
    packaged: Option<&InMemoryPackagedProject>,
    provider: &AssetSourceProvider,
    assets: &AssetLocations,
    scene_rel: &str,
    registry: &ComponentRegistry,
) -> Result<LoadedScene, String> {
    let source = SourcePath::new(scene_rel.to_owned()).map_err(|e| e.to_string())?;
    if let Some(packaged) = packaged {
        let (_, loaded) = packaged.load_packaged_scene(&source, registry, MAX_DOC_BYTES)?;
        return Ok(loaded);
    }
    load_scene_from_provider(provider, assets, &source, registry)
}

fn resolve_launch_path(path: &Path) -> Result<PathBuf, String> {
    if path.is_dir() {
        let candidate = path.join("project.voxy");
        if candidate.is_file() {
            return Ok(candidate);
        }
        return Err(format!(
            "directory {} does not contain project.voxy",
            path.display()
        ));
    }
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    Err(format!("launch path {} does not exist", path.display()))
}

pub(super) fn read_bounded_file(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let cap = u64::try_from(limit)
        .map_err(|e| e.to_string())?
        .saturating_add(1);
    let mut bytes = Vec::new();
    file.take(cap)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() > limit {
        return Err(format!("{} exceeds {limit} byte budget", path.display()));
    }
    Ok(bytes)
}

fn to_source_path(path: &Path) -> Result<SourcePath, String> {
    let text = path
        .to_str()
        .ok_or_else(|| "project relative path must be UTF-8".to_owned())?;
    SourcePath::new(text.to_owned()).map_err(|e| e.to_string())
}

fn load_scene_from_provider(
    provider: &AssetSourceProvider,
    assets: &AssetLocations,
    scene_src: &SourcePath,
    registry: &ComponentRegistry,
) -> Result<LoadedScene, String> {
    let raw = provider.read(&scene_src.observation_id(), MAX_DOC_BYTES)?;
    let text = std::str::from_utf8(&raw).map_err(|e| format!("scene UTF-8: {e}"))?;
    let (prefab_doc, _) =
        PrefabSceneDocument::from_json_migrated(text, registry).map_err(|e| e.to_string())?;
    let limits = PrefabLimits {
        max_objects: SCENE_CAPACITY,
        max_instances: 128,
        max_depth: 16,
    };
    let expanded = prefab_doc
        .expand(registry, limits, |id| {
            let path = assets.source(&AssetId(id.into())).ok_or_else(|| {
                voxy_scene::DocumentError::Invalid(format!("missing prefab {id}"))
            })?;
            let bytes = provider
                .read(&path.observation_id(), MAX_DOC_BYTES)
                .map_err(voxy_scene::DocumentError::Invalid)?;
            let sub_text = std::str::from_utf8(&bytes)
                .map_err(|e| voxy_scene::DocumentError::Invalid(format!("prefab UTF-8: {e}")))?;
            let (doc, _) = PrefabSceneDocument::from_json_migrated(sub_text, registry)?;
            Ok(doc)
        })
        .map_err(|e| e.to_string())?;
    expanded
        .document
        .load(registry, SCENE_CAPACITY)
        .map_err(|e| e.to_string())
}

pub(crate) fn load_optional_model_sidecar(
    provider: &impl store::ReadSource,
    source: &SourcePath,
) -> Result<Option<StandaloneModelImport>, String> {
    let sidecar =
        SourcePath::new(format!("{}.import.json", source.as_str())).map_err(|e| e.to_string())?;
    let Some(bytes) = provider.read_optional(&sidecar.observation_id(), 4096)? else {
        return Ok(None);
    };
    StandaloneModelImport::from_json(&bytes)
        .map(Some)
        .map_err(|e| format!("model sidecar: {e}"))
}

pub fn build_liquid_runtime(
    provider: &AssetSourceProvider,
    assets: &AssetLocations,
    scene: &voxy_scene::SceneGraph,
) -> Result<Option<voxy_gameplay::SceneLiquidRuntime>, String> {
    voxy_gameplay::load_scene_liquid(assets, scene, |id, limit| provider.read(id, limit))
}

#[cfg(test)]
mod model_import_tests {
    use super::*;
    use voxy_assets::ResourcePackage;
    use voxy_model::{ModelImportConfig, NormalImportMode};
    use voxy_render::{ObjAsset, ObjLimits, TextureWrap};

    fn packaged_sidecar(bytes: &[u8]) -> Result<StandaloneModelImport, String> {
        let package = ResourcePackage::capture(
            &[SourcePath::new("part.obj.import.json").unwrap()],
            PROJECT_PACKAGE_LIMITS,
            |_, _| Ok(bytes.to_vec()),
        )?;
        let archive = package.value().to_bytes(PROJECT_PACKAGE_LIMITS)?;
        let provider = AssetSourceProvider::from_package(
            ResourcePackage::from_bytes(&archive, PROJECT_PACKAGE_LIMITS)?.into(),
        );
        load_optional_model_sidecar(&provider, &SourcePath::new("part.obj").unwrap())?
            .ok_or_else(|| "missing packaged sidecar".into())
    }

    #[test]
    fn oversized_sidecar_is_not_absent() {
        let mut cfg = serde_json::to_vec(&ModelImportConfig::default()).unwrap();
        cfg.resize(4097, b' ');
        assert!(packaged_sidecar(&cfg).unwrap_err().contains("budget"));
    }

    #[test]
    fn model_import_accepts_legacy_and_current_editor_sidecars() {
        let legacy = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true}"#;
        assert_eq!(
            packaged_sidecar(legacy).unwrap(),
            ModelImportConfig::default()
        );

        let settings = ModelImportConfig {
            normals: NormalImportMode::Calculate,
            texture_wrap: TextureWrap::Mirror,
            texture_anisotropy: 8,
            uniform_scale: 2.0,
            ..ModelImportConfig::default()
        };
        let loaded = packaged_sidecar(&serde_json::to_vec_pretty(&settings).unwrap()).unwrap();
        assert_eq!(loaded, settings);
        assert_eq!(loaded.sampling().anisotropy, 8);
        assert_eq!(loaded.sampling().wrap_u, TextureWrap::Mirror);
        assert_eq!(loaded.sampling().wrap_v, TextureWrap::Mirror);
        let raw = ObjAsset::parse("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n", ObjLimits::default())
            .unwrap()
            .mesh
            .with_normals(vec![[1., 0., 0.]; 3])
            .unwrap();
        let mesh = loaded.static_mesh(&raw).unwrap();
        assert!(mesh.vertices().iter().any(|v| v.position == [2., 0., 0.]));
        assert!(
            mesh.authored_normals()
                .unwrap()
                .iter()
                .all(|n| n[2].abs() > 0.99)
        );
    }

    #[test]
    fn model_import_rejects_incompatible_anisotropy() {
        let invalid = ModelImportConfig {
            texture_anisotropy: 4,
            texture_mips: false,
            ..ModelImportConfig::default()
        };
        assert!(
            packaged_sidecar(&serde_json::to_vec(&invalid).unwrap())
                .unwrap_err()
                .contains("anisotropy")
        );
    }
}

#[cfg(test)]
mod audio_import_tests {
    use super::*;
    use voxy_assets::ResourcePackage;

    fn load(
        second: &str,
        recipe: Option<&str>,
        frames: u32,
        bus: u16,
    ) -> Result<std::collections::BTreeMap<String, voxy_audio::Clip>, String> {
        let mut scene = voxy_scene::SceneGraph::new(2);
        let mut assets = AssetLocations::new(2, 4096);
        for (index, (name, settings)) in [("tone", None), (second, recipe)].into_iter().enumerate()
        {
            let node = scene.spawn(None, Default::default()).unwrap();
            scene
                .insert_component(
                    node,
                    voxy_gameplay::AudioSource {
                        asset: name.into(),
                        import_settings: settings.map(str::to_owned),
                        bus,
                        gain: 1.,
                        looping: false,
                        spatial: false,
                        near: 0.,
                        far: 5.,
                        reverb_send: 1.0,
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.set_active(node, index == 0).unwrap();
            assets
                .bind(
                    AssetId(name.into()),
                    SourcePath::new(format!("{name}.wav")).unwrap(),
                )
                .unwrap();
        }
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + 2 * frames).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(48000_u32.to_le_bytes());
        wav.extend(96000_u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend((2 * frames).to_le_bytes());
        wav.resize(44 + 2 * frames as usize, 0);
        let paths: Vec<_> = assets.bindings().map(|(_, p)| p.clone()).collect();
        let package =
            ResourcePackage::capture(&paths, PROJECT_PACKAGE_LIMITS, |_, _| Ok(wav.clone()))?;
        let provider = AssetSourceProvider::from_package(
            ResourcePackage::from_bytes(
                &package.value().to_bytes(PROJECT_PACKAGE_LIMITS)?,
                PROJECT_PACKAGE_LIMITS,
            )?
            .into(),
        );
        store::ResourceStore::default().scene_clips(&provider, &assets, &scene, 48000)
    }
    #[test]
    fn shared_clip_requires_one_recipe_even_when_inactive() {
        assert_eq!(load("tone", None, 1, 0).unwrap().len(), 1);
        assert!(
            load("tone", Some("strict"), 1, 0)
                .unwrap_err()
                .contains("conflicting audio settings")
        );
        assert!(load("tone", None, 1, 16).unwrap_err().contains("audio bus"));
    }
    #[test]
    fn unique_clips_share_pcm_budget() {
        assert_eq!(load("echo", None, 240_000, 0).unwrap().len(), 2);
        assert!(load("echo", None, 240_001, 0).is_err_and(|e| e.contains("PCM budget")));
    }
}
