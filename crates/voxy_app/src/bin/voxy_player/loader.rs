//! Standalone component codecs, `.voxy`/`.voxypkg` project loading, and import sidecars
//! for the editor-free `voxy_player` executable.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use voxy_assets::{
    AssetId, AssetLocations, AssetSourceProvider, FileInputs, PROJECT_PACKAGE_LIMITS,
    ProjectDescriptor, SourcePath,
};
use voxy_gameplay::{FootBinding, ModelFootPlacement};
use voxy_model::{ModelAnimation, ModelRetarget};
use voxy_player::InMemoryPackagedProject;
use voxy_render::{OrbitView, SceneMesh, SceneVertex};
use voxy_scene::{ComponentRegistry, LoadedScene, PrefabLimits, PrefabSceneDocument};

pub const MAX_DOC_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 65_536;
pub const MAX_MANIFEST_ENTRIES: usize = 128;
pub const SCENE_CAPACITY: usize = 4096;

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandaloneMaterial {
    pub tint: [f32; 4],
    pub lit: bool,
}

impl Default for StandaloneMaterial {
    fn default() -> Self {
        Self {
            tint: [1.0; 4],
            lit: true,
        }
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandaloneLight {
    pub direction: [f32; 3],
    pub intensity: f32,
}

impl Default for StandaloneLight {
    fn default() -> Self {
        Self {
            direction: [0.4, 0.8, 1.0],
            intensity: 0.8,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StandaloneShadowFilter {
    #[default]
    Hard,
    Pcf3x3,
    Pcf5x5,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandaloneShadow {
    pub enabled: bool,
    pub center: [f32; 3],
    pub extent: [f32; 3],
    pub up: [f32; 3],
    pub resolution: u32,
    pub bias: f32,
    pub filter: StandaloneShadowFilter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandaloneShadowCaster {
    pub enabled: bool,
}

impl Default for StandaloneShadowCaster {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandaloneModelPart {
    pub node: u32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandaloneLocomotion {
    pub idle: String,
    pub moving: String,
    pub rising: String,
    pub falling: String,
    pub speed_threshold: f64,
    pub transition_seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandaloneModelImport {
    pub version: u32,
    pub uniform_scale: f32,
    pub swap_yz: bool,
    pub flip_v: bool,
    pub texture_linear: bool,
    pub texture_mips: bool,
}

impl Default for StandaloneModelImport {
    fn default() -> Self {
        Self {
            version: 1,
            uniform_scale: 1.0,
            swap_yz: false,
            flip_v: false,
            texture_linear: true,
            texture_mips: true,
        }
    }
}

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
    pub packaged: Option<InMemoryPackagedProject>,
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
        let packaged = InMemoryPackagedProject::from_vpak_bytes(&bytes, registry)?;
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
            packaged: Some(packaged),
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
        let source = SourcePath::new(scene_rel.to_owned()).map_err(|e| e.to_string())?;
        if let Some(packaged) = &self.packaged {
            let (_, loaded) = packaged.load_packaged_scene(&source, registry, MAX_DOC_BYTES)?;
            return Ok(loaded);
        }
        load_scene_from_provider(&self.provider, &self.assets, &source, registry)
    }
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

pub fn load_optional_model_sidecar(
    provider: &AssetSourceProvider,
    source: &SourcePath,
) -> Result<Option<StandaloneModelImport>, String> {
    let sidecar =
        SourcePath::new(format!("{}.import.json", source.as_str())).map_err(|e| e.to_string())?;
    let Ok(bytes) = provider.read(&sidecar.observation_id(), 4096) else {
        return Ok(None);
    };
    let cfg: StandaloneModelImport =
        serde_json::from_slice(&bytes).map_err(|e| format!("model sidecar: {e}"))?;
    if cfg.version != 1
        || !cfg.uniform_scale.is_finite()
        || !(0.001..=1000.0).contains(&cfg.uniform_scale)
    {
        return Err("invalid standalone model import sidecar".into());
    }
    Ok(Some(cfg))
}

pub fn apply_mesh_import_sidecar(
    mesh: &SceneMesh,
    cfg: StandaloneModelImport,
) -> Result<SceneMesh, String> {
    let s = cfg.uniform_scale;
    let map_pos = |p: [f32; 3]| -> [f32; 3] {
        let base = if cfg.swap_yz { [p[0], p[2], -p[1]] } else { p };
        [base[0] * s, base[1] * s, base[2] * s]
    };
    let vertices: Vec<SceneVertex> = mesh
        .vertices()
        .iter()
        .map(|v| {
            let mut next = *v;
            next.position = map_pos(v.position);
            if cfg.flip_v {
                next.uv[1] = 1.0 - v.uv[1];
            }
            next
        })
        .collect();
    let mut rebuilt =
        SceneMesh::new(vertices, mesh.indices().to_vec()).map_err(|e| e.to_string())?;
    if let Some(normals) = mesh.authored_normals() {
        let mapped: Vec<[f32; 3]> = normals
            .iter()
            .map(|&n| if cfg.swap_yz { [n[0], n[2], -n[1]] } else { n })
            .collect();
        rebuilt = rebuilt.with_normals(mapped).map_err(|e| e.to_string())?;
    }
    Ok(rebuilt.with_prepared_upload_streams())
}

pub fn load_scene_audio_clips(
    provider: &AssetSourceProvider,
    assets: &AssetLocations,
    scene: &voxy_scene::SceneGraph,
    rate: u32,
) -> Result<BTreeMap<String, voxy_audio::Clip>, String> {
    let snapshot = voxy_gameplay::extract_scene_audio(scene, 128).map_err(|e| e.to_string())?;
    let mut clips = BTreeMap::new();
    for source in snapshot.sources {
        if clips.contains_key(&source.descriptor.asset) {
            continue;
        }
        let path = assets
            .source(&AssetId(source.descriptor.asset.clone()))
            .ok_or_else(|| format!("missing audio asset {}", source.descriptor.asset))?;
        let settings = if let Some(cfg_asset) = &source.descriptor.import_settings {
            let cfg_path = assets
                .source(&AssetId(cfg_asset.clone()))
                .ok_or_else(|| format!("missing audio settings {cfg_asset}"))?;
            let raw = provider.read(&cfg_path.observation_id(), 4096)?;
            voxy_gameplay::AudioImportConfig::from_json(&raw)
                .and_then(|cfg| cfg.settings(rate))
                .map_err(|e| e.to_string())?
        } else {
            voxy_gameplay::AudioImportSettings {
                target_rate: rate,
                max_input_bytes: 8 * 1024 * 1024,
                max_frames: 480_000,
                max_filter_evaluations: 480_000 * 65,
            }
        };
        let imported =
            voxy_gameplay::import_wav_asset(path.observation_id(), settings, |id, limit| {
                provider.read(id, limit)
            })
            .map_err(|e| e.to_string())?;
        clips.insert(source.descriptor.asset, imported.value().clone());
    }
    Ok(clips)
}

pub fn build_liquid_runtime(
    provider: &AssetSourceProvider,
    assets: &AssetLocations,
    scene: &voxy_scene::SceneGraph,
) -> Result<Option<voxy_gameplay::SceneLiquidRuntime>, String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct MaterialFile {
        rest_density: f64,
        sound_speed: f64,
        viscosity: f64,
        #[serde(default)]
        optics: Option<[f32; 4]>,
    }
    let names: std::collections::BTreeSet<String> = scene
        .components::<voxy_gameplay::LiquidSource>()
        .map(|(_, s)| s.material_asset.clone())
        .collect();
    if names.is_empty()
        && scene
            .components::<voxy_gameplay::LiquidBody>()
            .next()
            .is_none()
    {
        return Ok(None);
    }
    let mut materials = Vec::new();
    for name in names {
        let src = assets
            .source(&AssetId(name.clone()))
            .ok_or_else(|| format!("missing liquid material {name}"))?;
        let raw = provider.read(&src.observation_id(), 65_536)?;
        let parsed: MaterialFile =
            serde_json::from_slice(&raw).map_err(|e| format!("liquid material {name}: {e}"))?;
        let _ = parsed.optics;
        materials.push((
            name,
            physics::liquid::Material {
                rest_density: parsed.rest_density,
                sound_speed: parsed.sound_speed,
                viscosity: parsed.viscosity,
            },
        ));
    }
    if materials.is_empty() {
        materials.push((
            "__empty-fluid-reference".into(),
            physics::liquid::Material::WATER,
        ));
    }
    voxy_gameplay::SceneLiquidRuntime::new(
        scene,
        materials,
        physics::liquid::Config::default(),
        128,
    )
    .map(Some)
    .map_err(|e| e.to_string())
}
