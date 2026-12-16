//! Project-scoped model import; external reads enter dependency observations.
use crate::EditorError;
use glam::{Mat4, Vec3};
#[cfg(test)]
use voxy_assets::FileInputs;
use voxy_assets::{AssetId, ImportInputs, SourcePath};
use voxy_render::{
    ImageAsset, ObjAsset, ObjLimits, SceneMesh, TextureFilter, TextureSampling, TextureWrap,
};
#[cfg(test)]
use voxy_render::{ImageLimits, SceneVertex};
use voxy_scene::Transform;
#[cfg(test)]
mod animated_tests;
pub(crate) mod asset_checkpoint;
pub(crate) mod catalog_checkpoint;
pub(crate) mod node_checkpoint;
pub(crate) mod publication_checkpoint;

/// Per-source bound shared by model import and its content watcher.
pub(crate) const MODEL_INPUTS: usize = 35;
pub(crate) const MODEL_INPUT_BYTES: usize = 32 * 1024 * 1024 + 4096;
pub(crate) const SOURCE_BYTES: usize = 16 * 1024 * 1024;

use voxy_model::ModelGeometry;
pub(crate) use voxy_model::ModelImportConfig;
#[cfg(test)]
use voxy_model::NormalImportMode;

pub(crate) fn save_model_settings(
    config: &ModelImportConfig,
    path: &std::path::Path,
) -> Result<(), EditorError> {
    config.validate()?;
    let bytes = serde_json::to_vec_pretty(config)?;
    voxy_assets::save_atomic_file(path, &bytes, voxy_model::MAX_IMPORT_CONFIG_BYTES)
        .map_err(|e| EditorError::from(e.to_string()))
}

pub(crate) fn model_sidecar_for(source: &SourcePath) -> Result<SourcePath, EditorError> {
    SourcePath::new(format!("{}.import.json", source.as_str())).map_err(EditorError::from)
}

// Current common editor/build manifest policy; descriptor/scene budgets differ.
pub(crate) const MANIFEST_ENTRIES: usize = 128;
pub(crate) const MANIFEST_BYTES: usize = 64 * 1024;
pub(crate) fn manifest_locations(bytes: &[u8]) -> Result<voxy_assets::AssetLocations, EditorError> {
    voxy_assets::AssetLocations::from_json(
        std::str::from_utf8(bytes)?,
        MANIFEST_ENTRIES,
        MANIFEST_BYTES,
        MANIFEST_BYTES,
    )
    .map_err(EditorError::from)
}

pub(crate) fn model_inventory(
    bytes: &[u8],
) -> Result<std::collections::BTreeSet<AssetId>, EditorError> {
    let locations = manifest_locations(bytes)?;
    Ok(locations
        .bindings()
        .filter(|(_, source)| {
            std::path::Path::new(source.as_str())
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| {
                    matches!(
                        e.to_ascii_lowercase().as_str(),
                        "obj" | "gltf" | "glb" | "vmodel"
                    )
                })
        })
        .map(|(id, _)| id.clone())
        .collect())
}

pub(crate) use voxy_model::ImportedNode;
#[derive(Clone, Debug)]
pub(crate) struct EditorAsset {
    pub mesh: SceneMesh,
    pub lod: Option<std::sync::Arc<voxy_render::CertifiedLodIndexSet>>,
    pub animated: Option<std::sync::Arc<voxy_model::ModelAsset>>,
    pub skinned_lod: Option<std::sync::Arc<voxy_render::SkinnedLodMesh>>,
    pub nodes: Vec<ImportedNode>,
    pub images: Vec<ImageAsset>,
    /// Whole-model certified-LOD texture binding (base and all coarse levels).
    pub texture: Option<voxy_model::ModelTexture>,
    /// Per-node static certificates selected by `editor.model-part.v1`.
    pub part_lods:
        std::collections::BTreeMap<u32, std::sync::Arc<voxy_render::CertifiedLodIndexSet>>,
    /// Optional per-part texture overrides; otherwise the node's base binding.
    pub part_textures: std::collections::BTreeMap<u32, voxy_model::ModelTexture>,
}
impl From<ObjAsset> for EditorAsset {
    fn from(value: ObjAsset) -> Self {
        Self {
            mesh: value.mesh.with_prepared_upload_streams(),
            lod: None,
            animated: None,
            skinned_lod: None,
            nodes: vec![],
            images: vec![],
            texture: None,
            part_lods: std::collections::BTreeMap::new(),
            part_textures: std::collections::BTreeMap::new(),
        }
    }
}
impl EditorAsset {
    pub fn mesh_for(&self, part: Option<u32>) -> Option<&SceneMesh> {
        match part {
            None => Some(&self.mesh),
            Some(index) => self.nodes.get(index as usize)?.mesh.as_ref(),
        }
    }
    /// Sorted material keys exposed by this import for per-material settings.
    ///
    /// Animated primitives report their key first; static glTF nodes report the
    /// material of each mesh primitive. Sources without material records (OBJ)
    /// report [`voxy_model::DEFAULT_MATERIAL_KEY`].
    pub fn material_keys(&self) -> Vec<String> {
        let mut keys = std::collections::BTreeSet::new();
        if let Some(model) = &self.animated {
            keys.extend(model.primitives.iter().map(|p| p.material.clone()));
        }
        for node in &self.nodes {
            if node.mesh.is_some() || node.image.is_some() {
                keys.insert(node.material.clone());
            }
        }
        if keys.is_empty() && !self.mesh.vertices().is_empty() {
            keys.insert(voxy_model::DEFAULT_MATERIAL_KEY.to_owned());
        }
        keys.into_iter().collect()
    }
}
fn external(source: &SourcePath, uri: &str) -> Result<AssetId, EditorError> {
    Ok(source.sibling(uri)?.observation_id())
}
fn observe(
    read: &impl Fn(&AssetId, usize) -> Result<Option<Vec<u8>>, String>,
    inputs: &mut ImportInputs,
    id: AssetId,
) -> Result<Vec<u8>, EditorError> {
    inputs
        .read(id, |id, limit| {
            read(id, limit.min(SOURCE_BYTES))?.ok_or_else(|| format!("missing source {}", id.0))
        })
        .map(|snapshot| snapshot.bytes.to_vec())
        .map_err(|e| format!("{e:?}"))
        .map_err(Into::into)
}
/// Bounded import: static material nodes/textures or explicit skeletal/clip data
/// through the renderer's model parser. Skeletal previews use the bind pose;
/// unsupported material maps, morphs and interpolation reject in that parser.
#[cfg(test)]
pub(crate) fn load(
    source: &SourcePath,
    provider: &FileInputs,
    inputs: &mut ImportInputs,
) -> Result<EditorAsset, EditorError> {
    load_from(
        source,
        &|id, limit| provider.read_optional(id, limit),
        inputs,
    )
}

pub(crate) fn load_from(
    source: &SourcePath,
    read: &impl Fn(&AssetId, usize) -> Result<Option<Vec<u8>>, String>,
    inputs: &mut ImportInputs,
) -> Result<EditorAsset, EditorError> {
    let sidecar_cfg = observe_optional_model_sidecar(source, read, inputs)?;
    let mut asset = load_from_raw(source, read, inputs)?;
    if let Some(cfg) = sidecar_cfg {
        apply_model_import_config(&mut asset, cfg)?;
    }
    Ok(asset)
}

fn observe_optional_model_sidecar(
    source: &SourcePath,
    read: &impl Fn(&AssetId, usize) -> Result<Option<Vec<u8>>, String>,
    inputs: &mut ImportInputs,
) -> Result<Option<ModelImportConfig>, EditorError> {
    let sidecar_id = model_sidecar_for(source)?.observation_id();
    let Some(snapshot) = inputs
        .probe_optional(sidecar_id, |id, limit| read(id, limit.min(4096)))
        .map_err(|e| format!("model import sidecar: {e:?}"))?
    else {
        return Ok(None);
    };
    Ok(Some(ModelImportConfig::from_json(&snapshot.bytes)?))
}

/// Applies geometry and texture sampling settings to an imported asset.
///
/// Static meshes and node offsets/transforms use model-wide geometry fields.
/// Texture sampling is resolved per material key with field-by-field fallback to
/// the model-wide fields, so unlisted materials keep the model-wide settings.
fn apply_model_import_config(
    asset: &mut EditorAsset,
    cfg: ModelImportConfig,
) -> Result<(), EditorError> {
    cfg.validate()?;
    let is_static = asset.lod.is_none() && asset.skinned_lod.is_none() && asset.animated.is_none();
    let update_mesh = is_static && cfg.changes_static_mesh();
    if update_mesh {
        asset.mesh = cfg.static_mesh(&asset.mesh)?;
    }
    // Animated imports store their texture bindings on primitives, with no static nodes.
    if let Some(model) = &mut asset.animated {
        cfg.apply_to_primitives(&mut std::sync::Arc::make_mut(model).primitives);
    }
    for node in &mut asset.nodes {
        if update_mesh {
            node.local.translation = cfg.translation(node.local.translation);
            if let Some(mesh) = &node.mesh {
                node.mesh = Some(cfg.static_mesh(mesh)?);
            }
        }
    }
    cfg.apply_to_nodes(&mut asset.nodes);
    // Certified whole-model and explicit part texture bindings resolve
    // sampling through the same model-wide/per-material sidecar rules.
    if let Some(texture) = &mut asset.texture {
        *texture = cfg.resolve_texture(voxy_model::DEFAULT_MATERIAL_KEY, *texture);
    }
    for texture in asset.part_textures.values_mut() {
        *texture = cfg.resolve_texture(voxy_model::DEFAULT_MATERIAL_KEY, *texture);
    }
    Ok(())
}

fn load_from_raw(
    source: &SourcePath,
    read: &impl Fn(&AssetId, usize) -> Result<Option<Vec<u8>>, String>,
    inputs: &mut ImportInputs,
) -> Result<EditorAsset, EditorError> {
    let bytes = observe(read, inputs, source.observation_id())?;
    let id = source.observation_id();
    let extension = std::path::Path::new(&id.0)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if extension == "vmodel" {
        return load_lod_model(source, read, inputs, &bytes);
    }
    if extension == "obj" {
        return ObjAsset::parse(
            std::str::from_utf8(&bytes)?,
            ObjLimits {
                source_bytes: 16 * 1024 * 1024,
                attributes: 65_536,
                vertices: 65_536,
                triangles: 65_536,
            },
        )
        .map(Into::into)
        .map_err(EditorError::from);
    }
    if extension != "gltf" && extension != "glb" {
        return Err("expected OBJ, glTF, GLB or VMODEL".into());
    }
    match voxy_model::import_project_gltf(&bytes, |uri| {
        observe(read, inputs, external(source, uri)?)
    })? {
        voxy_model::ImportedGltf::Static {
            mesh,
            nodes,
            images,
        } => Ok(EditorAsset {
            mesh,
            nodes,
            images,
            lod: None,
            animated: None,
            skinned_lod: None,
            texture: None,
            part_lods: std::collections::BTreeMap::new(),
            part_textures: std::collections::BTreeMap::new(),
        }),
        voxy_model::ImportedGltf::Animated { buffers, images } => {
            load_animated_model(&bytes, &buffers, images)
        }
    }
}

fn load_animated_model(
    bytes: &[u8],
    buffers: &[Vec<u8>],
    images: Vec<ImageAsset>,
) -> Result<EditorAsset, EditorError> {
    let buffers: Vec<_> = buffers.iter().map(Vec::as_slice).collect();
    let model = voxy_model::ModelAsset::parse_animated(
        bytes,
        &buffers,
        voxy_model::ModelLimits {
            bytes: 32 * 1024 * 1024,
            vertices: 65_536,
            indices: 196_608,
            keys: 65_536,
        },
    )
    .map_err(|error| format!("animated model import: {error}"))?;
    if model.primitives.len() > 128 {
        return Err("animated primitive budget exceeded".into());
    }
    let meshes = model.scene_meshes_frame(&model.bind_frame()?)?;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut normals = Vec::new();
    for mesh in meshes {
        let offset = u32::try_from(vertices.len())?;
        vertices.extend_from_slice(mesh.vertices());
        if let Some(stream) = mesh.authored_normals() {
            normals.extend_from_slice(stream);
        } else {
            normals.resize(normals.len() + mesh.vertices().len(), [0.; 3]);
        }
        indices.extend(mesh.indices().iter().map(|index| index + offset));
    }
    Ok(EditorAsset {
        mesh: SceneMesh::new(vertices, indices).and_then(|mesh| mesh.with_normals(normals))?,
        animated: Some(std::sync::Arc::new(model)),
        skinned_lod: None,
        lod: None,
        nodes: Vec::new(),
        images,
        texture: None,
        part_lods: std::collections::BTreeMap::new(),
        part_textures: std::collections::BTreeMap::new(),
    })
}

fn decode_model_texture(
    source: &SourcePath,
    path: &str,
    read: &impl Fn(&AssetId, usize) -> Result<Option<Vec<u8>>, String>,
    inputs: &mut ImportInputs,
) -> Result<(ImageAsset, voxy_model::ModelTexture), EditorError> {
    let bytes = observe(read, inputs, external(source, path)?)
        .map_err(|error| format!("model texture {path}: {error}"))?;
    let image = ImageAsset::decode(&bytes, voxy_render::ImageLimits::default())
        .map_err(|error| format!("model texture {path}: {error}"))?;
    Ok((image, voxy_model::recipe_texture_binding(None, 0)))
}

#[expect(
    clippy::too_many_lines,
    reason = "one recipe import validates, observes and stages base, LOD and texture inputs"
)]
fn load_lod_model(
    source: &SourcePath,
    read: &impl Fn(&AssetId, usize) -> Result<Option<Vec<u8>>, String>,
    inputs: &mut ImportInputs,
    bytes: &[u8],
) -> Result<EditorAsset, EditorError> {
    let recipe = voxy_model::LodModelRecipe::parse(bytes)?;
    let base_id = external(source, &recipe.base)?;
    let extension = std::path::Path::new(&base_id.0)
        .extension()
        .and_then(|e| e.to_str())
        .ok_or("LOD model base missing extension")?
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "obj" | "gltf" | "glb") {
        return Err("LOD model base must be OBJ, glTF or GLB".into());
    }
    let base_source = SourcePath::new(base_id.0)?;
    let mut asset = load_from(&base_source, read, inputs)?;
    let certificate = observe(read, inputs, external(source, &recipe.certificate)?)?;
    let limits = voxy_render::LodArchiveLimits {
        bytes: 16 * 1024 * 1024,
        positions: 65_536,
        levels: 8,
        indices: 1_572_864,
        cells: 262_144,
    };
    let morph_limits = voxy_render::MorphLodArchiveLimits {
        bytes: 16 * 1024 * 1024,
        positions: 65_536,
        levels: 8,
        indices: 1_572_864,
        cells: 262_144,
        morphs: 256,
        morph_vectors: 1_500_000,
    };
    if let Some(model) = &asset.animated {
        if !recipe.parts.is_empty() {
            return Err("model part certificates require a static glTF base".into());
        }
        if recipe.texture.is_some() {
            return Err("model texture binding requires a static base".into());
        }
        if model.primitives.len() != 1 {
            return Err("skeletal LOD requires one primitive".into());
        }
        let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
            return Err("animated LOD requires a skinned primitive".into());
        };
        let mesh = std::sync::Arc::new(mesh.clone());
        let source = if model.has_morph() {
            let names = model.morph_target_names(0)?;
            let morph = model
                .morph_source(0)?
                .ok_or("morph LOD requires a morph source")?;
            voxy_render::decode_skinned_morph_lod_archive(
                mesh,
                std::sync::Arc::new(morph),
                &names,
                &certificate,
                morph_limits,
            )
            .map_err(|error| format!("skeletal LOD verification: {error}"))?
        } else {
            voxy_render::decode_skinned_lod_archive(mesh, &certificate, limits)
                .map_err(|error| format!("skeletal LOD verification: {error}"))?
        };
        // Validate the bind palette now, before source/dependency publication.
        let palette = model.skin_matrices(&model.skeleton.bind_pose())?;
        if model.has_morph() {
            let frame = model.bind_frame()?;
            let weights = model.frame_weights(&frame)?;
            let bind_weights = weights.first().map_or(&[][..], Vec::as_slice);
            let bind = source.prepare_morph(&palette, Mat4::IDENTITY, bind_weights);
            if let Err(error) = bind {
                if !matches!(error, voxy_render::SkinnedLodError::MorphWeightOutOfBounds) {
                    return Err(error.into());
                }
                // Authored defaults outside the certified domain never select a
                // proven level; still validate the morph/skin path at the origin
                // of the certified weight domain before publication.
                let zeros = vec![0.0_f32; bind_weights.len()];
                source.prepare_morph(&palette, Mat4::IDENTITY, &zeros)?;
            }
        } else {
            source.prepare(&palette, Mat4::IDENTITY)?;
        }
        asset.skinned_lod = Some(std::sync::Arc::new(source));
        return Ok(asset);
    }
    let artifact = voxy_render::decode_lod_archive(&certificate, limits)
        .map_err(|e| format!("LOD certificate verification: {e:?}"))?;
    voxy_render::SceneRenderer::certified_lod_mesh_allocation_bytes(&asset.mesh, &artifact)
        .map_err(|e| format!("LOD base identity: {e:?}"))?;
    if !recipe.parts.is_empty() && extension == "obj" {
        return Err("model part certificates require a glTF hierarchy".into());
    }
    let mut part_lods = std::collections::BTreeMap::new();
    let mut part_textures = std::collections::BTreeMap::new();
    for part in &recipe.parts {
        let Some(node) = asset.nodes.get(part.node as usize) else {
            return Err(format!("model recipe part {} is out of range", part.node).into());
        };
        let Some(mesh) = &node.mesh else {
            return Err(format!("model recipe part {} has no mesh", part.node).into());
        };
        let part_certificate = observe(read, inputs, external(source, &part.certificate)?)?;
        let archive = voxy_render::decode_lod_archive(&part_certificate, limits)
            .map_err(|e| format!("model recipe part {} certificate: {e:?}", part.node))?;
        voxy_render::SceneRenderer::certified_lod_mesh_allocation_bytes(mesh, &archive)
            .map_err(|e| format!("model recipe part {} base identity: {e:?}", part.node))?;
        part_lods.insert(part.node, std::sync::Arc::new(archive));
        if let Some(path) = &part.texture {
            let (image, mut binding) = decode_model_texture(source, path, read, inputs)?;
            binding.image = asset.images.len();
            asset.images.push(image);
            part_textures.insert(part.node, binding);
        }
    }
    asset.texture = if let Some(path) = &recipe.texture {
        let (image, mut binding) = decode_model_texture(source, path, read, inputs)?;
        binding.image = asset.images.len();
        asset.images.push(image);
        Some(binding)
    } else if extension != "obj" {
        match voxy_model::static_texture_binding(&asset.nodes) {
            voxy_model::StaticTextureBinding::Single(binding) => {
                if asset.images.get(binding.image).is_none() {
                    return Err(format!("model texture image {} is missing", binding.image).into());
                }
                Some(binding)
            }
            voxy_model::StaticTextureBinding::Multiple | voxy_model::StaticTextureBinding::None => {
                None
            }
        }
    } else {
        None
    };
    asset.part_lods = part_lods;
    asset.part_textures = part_textures;
    asset.lod = Some(std::sync::Arc::new(artifact));
    Ok(asset)
}

#[cfg(test)]
mod lod_model_tests {
    use super::*;

    #[test]
    fn optional_import_settings_only_allow_absent_files() {
        let temp = crate::project_prefab_tests::Temp::new();
        std::fs::write(
            temp.0.join("part.obj"),
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
        )
        .unwrap();
        let provider = FileInputs::new(&temp.0).unwrap();
        let project =
            crate::prefab_authoring::AuthoringProject::new(&temp.0, &crate::InputRecipe::Direct)
                .unwrap();
        let source = SourcePath::new("part.obj").unwrap();
        let sidecar = temp.0.join("part.obj.import.json");
        let model = || load(&source, &provider, &mut ImportInputs::new(2, 8192));
        let draft = || project.model_settings_draft("part.obj");
        assert!(model().is_ok());
        assert!(!draft().unwrap().sidecar_existed);
        let mut bytes = serde_json::to_vec(&ModelImportConfig::default()).unwrap();
        bytes.resize(4096, b' ');
        std::fs::write(&sidecar, &bytes).unwrap();
        assert!(model().is_ok());
        assert!(draft().unwrap().sidecar_existed);
        bytes.push(b' ');
        std::fs::write(&sidecar, &bytes).unwrap();
        assert!(model().is_err());
        assert!(draft().is_err());
        std::fs::remove_file(&sidecar).unwrap();
        std::fs::create_dir(sidecar).unwrap();
        assert!(model().is_err());
        assert!(draft().is_err());
    }
    #[test]
    fn absent_model_sidecar_is_recorded_as_an_optional_watch_and_created_sidecar_applies() {
        let temp = crate::project_prefab_tests::Temp::new();
        std::fs::write(
            temp.0.join("part.obj"),
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
        )
        .unwrap();
        let provider = FileInputs::new(&temp.0).unwrap();
        let source = SourcePath::new("part.obj").unwrap();
        let sidecar = AssetId("part.obj.import.json".into());
        let mut inputs = ImportInputs::new(2, 8192);
        let asset = load(&source, &provider, &mut inputs).unwrap();
        assert!(
            inputs
                .observations()
                .contains_key(&AssetId("part.obj".into()))
        );
        assert!(!inputs.observations().contains_key(&sidecar));
        assert_eq!(
            inputs
                .optional_watches()
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
            vec![sidecar.clone()]
        );
        inputs
            .finish(asset, |id, limit| provider.read(id, limit))
            .unwrap();

        let config = ModelImportConfig {
            uniform_scale: 2.0,
            ..Default::default()
        };
        std::fs::write(
            temp.0.join("part.obj.import.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        let mut inputs = ImportInputs::new(2, 8192);
        let asset = load(&source, &provider, &mut inputs).unwrap();
        assert!(inputs.optional_watches().is_empty());
        assert!(inputs.observations().contains_key(&sidecar));
        assert_eq!(asset.mesh.vertices()[1].position[0], 2.0);
        inputs
            .finish(asset, |id, limit| provider.read(id, limit))
            .unwrap();
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn model_certificate_identity_and_dependency_publication() {
        let root = std::env::temp_dir().join(format!("voxy-lod-model-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n";
        std::fs::write(root.join("base.obj"), obj).unwrap();
        let base = ObjAsset::parse(obj, ObjLimits::default()).unwrap();
        let positions: Vec<_> = base.mesh.vertices().iter().map(|v| v.position).collect();
        let indices = base.mesh.indices();
        let surface = voxy_render::LodSurface {
            positions: &positions,
            indices,
        };
        let witnesses =
            voxy_render::generate_subdivided_lod_witnesses(surface, surface, 0, 100).unwrap();
        let bytes = voxy_render::encode_lod_archive(
            &positions,
            indices,
            &[voxy_render::CertifiedLodSubdivisionVariant {
                indices: indices.to_vec(),
                source_to_variant: witnesses.source_to_approximation,
                variant_to_source: witnesses.approximation_to_source,
            }],
            voxy_render::LodArchiveLimits {
                bytes: 4096,
                positions: 3,
                levels: 2,
                indices: 6,
                cells: 2,
            },
        )
        .unwrap();
        std::fs::write(root.join("proof.lod"), &bytes).unwrap();
        std::fs::write(
            root.join("mesh.vmodel"),
            br#"{"version":1,"base":"base.obj","certificate":"proof.lod"}"#,
        )
        .unwrap();
        let source = SourcePath::new("mesh.vmodel").unwrap();
        let provider = FileInputs::new(&root).unwrap();
        let mut inputs = ImportInputs::new(3, 32 * 1024);
        let asset = load(&source, &provider, &mut inputs).unwrap();
        assert_eq!(inputs.observations().len(), 3);
        assert_eq!(asset.lod.as_ref().unwrap().indices().levels().len(), 2);
        let whole_limits = asset_checkpoint::EditorAssetCheckpointLimits::default();
        let whole_checkpoint = asset_checkpoint::EditorAssetCheckpoint::capture(
            &[std::sync::Arc::new(asset.clone())],
            whole_limits,
        )
        .unwrap();
        std::fs::write(
            root.join("whole-static.voxyeda"),
            whole_checkpoint.to_bytes(whole_limits).unwrap(),
        )
        .unwrap();
        asset_checkpoint::retain_evidence(
            "static-lod.voxyeda",
            &whole_checkpoint.to_bytes(whole_limits).unwrap(),
        );
        let checkpoint_limits = voxy_render::LodArchiveLimits {
            bytes: 4096,
            positions: 3,
            levels: 2,
            indices: 6,
            cells: 2,
        };
        let checkpoint = asset
            .lod
            .as_ref()
            .unwrap()
            .checkpoint(checkpoint_limits)
            .unwrap();
        std::fs::write(
            root.join("accepted-lod.json"),
            checkpoint.to_json(checkpoint_limits.bytes).unwrap(),
        )
        .unwrap();
        let mut app = crate::App::new(&root.join("mesh.vmodel"), false).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app
            .catalog
            .snapshot(app.id.as_ref().expect("model-only fixture"))
            .is_none()
        {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let last_good = app
            .catalog
            .snapshot(app.id.as_ref().expect("model-only fixture"))
            .unwrap();
        std::fs::write(root.join("proof.lod"), b"changed").unwrap();
        while app.failed_at.is_none() {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(std::sync::Arc::ptr_eq(
            &last_good,
            &app.catalog
                .snapshot(app.id.as_ref().expect("model-only fixture"))
                .unwrap()
        ));

        assert!(
            inputs
                .finish(asset, |id, limit| provider.read(id, limit))
                .is_err()
        );
        assert!(load(&source, &provider, &mut ImportInputs::new(3, 32 * 1024)).is_err());
        std::fs::write(root.join("proof.lod"), &bytes).unwrap();
        while std::sync::Arc::ptr_eq(
            &last_good,
            &app.catalog
                .snapshot(app.id.as_ref().expect("model-only fixture"))
                .unwrap(),
        ) {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(
            app.catalog
                .snapshot(app.id.as_ref().expect("model-only fixture"))
                .unwrap()
                .value()
                .lod
                .is_some()
        );
        app.stop_workers().unwrap();
        std::fs::write(root.join("base.obj"), obj.replace("v 1 0 0", "v 2 0 0")).unwrap();
        assert!(
            load(&source, &provider, &mut ImportInputs::new(3, 32 * 1024))
                .unwrap_err()
                .to_string()
                .contains("LOD base identity")
        );
        std::fs::write(
            root.join("mesh.vmodel"),
            br#"{"version":2,"base":"base.obj","certificate":"proof.lod"}"#,
        )
        .unwrap();
        assert!(load(&source, &provider, &mut ImportInputs::new(3, 32 * 1024)).is_err());
        for filename in ["base.obj", "proof.lod", "mesh.vmodel"] {
            std::fs::remove_file(root.join(filename)).unwrap();
        }
        let restored_lod = voxy_render::CertifiedLodCheckpoint::from_json(
            &std::fs::read_to_string(root.join("accepted-lod.json")).unwrap(),
            checkpoint_limits.bytes,
        )
        .unwrap()
        .prepare(checkpoint_limits)
        .unwrap();
        assert_eq!(
            restored_lod.checkpoint(checkpoint_limits).unwrap(),
            checkpoint
        );
        let whole_assets = asset_checkpoint::EditorAssetCheckpoint::from_bytes(
            &std::fs::read(root.join("whole-static.voxyeda")).unwrap(),
            whole_limits,
        )
        .unwrap()
        .prepare(whole_limits)
        .unwrap();
        assert_eq!(
            asset_checkpoint::EditorAssetCheckpoint::capture(&whole_assets, whole_limits).unwrap(),
            whole_checkpoint
        );
        assert_eq!(
            whole_assets[0]
                .lod
                .as_ref()
                .unwrap()
                .checkpoint(checkpoint_limits)
                .unwrap(),
            checkpoint
        );
        let policy = voxy_render::LodPolicy {
            target_pixels: 1.0,
            hysteresis: 0.1,
        };
        for frame in 0..120 {
            let pixels = 0.05 + f64::from(frame) / 5.;
            assert_eq!(
                policy.select(
                    last_good.value().lod.as_ref().unwrap().indices().levels(),
                    1.0,
                    pixels,
                    None
                ),
                policy.select(restored_lod.indices().levels(), 1.0, pixels, None)
            );
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    fn encode_glb(document: &serde_json::Value, bin: &[u8]) -> Vec<u8> {
        let json = serde_json::to_vec(document).unwrap();
        let json_padded = (json.len() + 3) & !3;
        let bin_padded = (bin.len() + 3) & !3;
        let total = 12 + 8 + json_padded + 8 + bin_padded;
        let mut glb = Vec::with_capacity(total);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2_u32.to_le_bytes());
        glb.extend_from_slice(&(total as u32).to_le_bytes());
        glb.extend_from_slice(&(json_padded as u32).to_le_bytes());
        glb.extend_from_slice(b"JSON");
        glb.extend_from_slice(&json);
        glb.resize(glb.len() + json_padded - json.len(), b' ');
        glb.extend_from_slice(&(bin_padded as u32).to_le_bytes());
        glb.extend_from_slice(b"BIN\0");
        glb.extend_from_slice(bin);
        glb.resize(glb.len() + bin_padded - bin.len(), 0);
        glb
    }

    /// Minimal skinned GLB, optionally with a morph target equal to the base
    /// positions and an authored weight default.
    #[expect(
        clippy::too_many_lines,
        reason = "one inline glTF document supplies the skinned morph import fixture"
    )]
    fn skinned_glb_fixture(with_morph: bool, weight: f32) -> Vec<u8> {
        let mut bin = Vec::new();
        for point in [
            [0.0_f32, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ] {
            for value in point {
                bin.extend_from_slice(&value.to_le_bytes());
            }
        }
        for _ in 0..4 {
            for value in [0.0_f32, 0.0, 1.0] {
                bin.extend_from_slice(&value.to_le_bytes());
            }
        }
        for _ in 0..4 {
            for value in [0_u16, 0, 0, 0] {
                bin.extend_from_slice(&value.to_le_bytes());
            }
        }
        for _ in 0..4 {
            for value in [1.0_f32, 0.0, 0.0, 0.0] {
                bin.extend_from_slice(&value.to_le_bytes());
            }
        }
        for index in [0_u16, 1, 2, 0, 2, 3] {
            bin.extend_from_slice(&index.to_le_bytes());
        }
        for value in [0.0_f32, 1.0] {
            bin.extend_from_slice(&value.to_le_bytes());
        }
        for point in [[0.0_f32, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for value in point {
                bin.extend_from_slice(&value.to_le_bytes());
            }
        }
        let mut document = serde_json::json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [
                {"name": "root", "children": [1]},
                {"mesh": 0, "skin": 0}
            ],
            "skins": [{"joints": [0]}],
            "meshes": [{
                "primitives": [{
                    "attributes": {
                        "POSITION": 0,
                        "NORMAL": 1,
                        "JOINTS_0": 2,
                        "WEIGHTS_0": 3
                    },
                    "indices": 4
                }]
            }],
            "animations": [{
                "name": "bob",
                "samplers": [{"input": 5, "output": 6, "interpolation": "LINEAR"}],
                "channels": [{"sampler": 0, "target": {"node": 0, "path": "translation"}}]
            }],
            "accessors": [
                {
                    "bufferView": 0,
                    "componentType": 5126,
                    "count": 4,
                    "type": "VEC3",
                    "min": [0.0, 0.0, 0.0],
                    "max": [1.0, 1.0, 0.0]
                },
                {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
                {"bufferView": 2, "componentType": 5123, "count": 4, "type": "VEC4"},
                {"bufferView": 3, "componentType": 5126, "count": 4, "type": "VEC4"},
                {"bufferView": 4, "componentType": 5123, "count": 6, "type": "SCALAR"},
                {
                    "bufferView": 5,
                    "componentType": 5126,
                    "count": 2,
                    "type": "SCALAR",
                    "min": [0.0],
                    "max": [1.0]
                },
                {"bufferView": 6, "componentType": 5126, "count": 2, "type": "VEC3"}
            ],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 48, "target": 34962},
                {"buffer": 0, "byteOffset": 48, "byteLength": 48, "target": 34962},
                {"buffer": 0, "byteOffset": 96, "byteLength": 32, "target": 34962},
                {"buffer": 0, "byteOffset": 128, "byteLength": 64, "target": 34962},
                {"buffer": 0, "byteOffset": 192, "byteLength": 12, "target": 34963},
                {"buffer": 0, "byteOffset": 204, "byteLength": 8},
                {"buffer": 0, "byteOffset": 212, "byteLength": 24}
            ],
            "buffers": [{"byteLength": 236}]
        });
        if with_morph {
            document["meshes"][0]["primitives"][0]["targets"] =
                serde_json::json!([{"POSITION": 0}]);
            document["meshes"][0]["weights"] = serde_json::json!([weight]);
            document["nodes"][1]["weights"] = serde_json::json!([weight]);
        }
        encode_glb(&document, &bin)
    }

    /// Builds a two-level morph archive bound to `glb` with the given weight bound.
    fn morph_archive_for(glb: &[u8], bound: f32) -> Vec<u8> {
        let model = voxy_model::ModelAsset::parse_animated(
            glb,
            &[],
            voxy_model::ModelLimits {
                bytes: 32 * 1024 * 1024,
                vertices: 65_536,
                indices: 196_608,
                keys: 65_536,
            },
        )
        .unwrap();
        let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
            panic!("skinned fixture required");
        };
        let morph = model.morph_source(0).unwrap().unwrap();
        let names = model.morph_target_names(0).unwrap();
        let positions: Vec<_> = mesh.vertices().iter().map(|v| v.position).collect();
        let source = voxy_render::LodSurface {
            positions: &positions,
            indices: mesh.indices(),
        };
        let approximation = voxy_render::LodSurface {
            positions: &positions,
            indices: &[0, 1, 2],
        };
        let proof =
            voxy_render::generate_subdivided_lod_witnesses(source, approximation, 0, 100).unwrap();
        voxy_render::encode_skinned_morph_lod_archive(
            mesh,
            &morph,
            &names,
            &vec![bound; names.len()],
            &[voxy_render::CertifiedLodSubdivisionVariant {
                indices: vec![0, 1, 2],
                source_to_variant: proof.source_to_approximation,
                variant_to_source: proof.approximation_to_source,
            }],
            voxy_render::MorphLodArchiveLimits {
                bytes: 4096,
                positions: 4,
                levels: 2,
                indices: 9,
                cells: 3,
                morphs: 1,
                morph_vectors: 4,
            },
        )
        .unwrap()
    }

    fn legacy_skinned_archive() -> Vec<u8> {
        let glb = skinned_glb_fixture(false, 0.0);
        let model = voxy_model::ModelAsset::parse_animated(
            &glb,
            &[],
            voxy_model::ModelLimits {
                bytes: 32 * 1024 * 1024,
                vertices: 65_536,
                indices: 196_608,
                keys: 65_536,
            },
        )
        .unwrap();
        let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
            panic!("skinned fixture required");
        };
        let positions: Vec<_> = mesh.vertices().iter().map(|v| v.position).collect();
        let source = voxy_render::LodSurface {
            positions: &positions,
            indices: mesh.indices(),
        };
        let approximation = voxy_render::LodSurface {
            positions: &positions,
            indices: &[0, 1, 2],
        };
        let proof =
            voxy_render::generate_subdivided_lod_witnesses(source, approximation, 0, 100).unwrap();
        voxy_render::encode_lod_archive(
            &positions,
            mesh.indices(),
            &[voxy_render::CertifiedLodSubdivisionVariant {
                indices: vec![0, 1, 2],
                source_to_variant: proof.source_to_approximation,
                variant_to_source: proof.approximation_to_source,
            }],
            voxy_render::LodArchiveLimits {
                bytes: 4096,
                positions: 4,
                levels: 2,
                indices: 9,
                cells: 3,
            },
        )
        .unwrap()
    }

    #[test]
    fn morph_lod_recipe_accepts_certified_morph_archive_and_rejects_mismatches() {
        let temp = crate::project_prefab_tests::Temp::new();
        let glb = skinned_glb_fixture(true, 0.5);
        let archive = morph_archive_for(&glb, 1.0);
        std::fs::write(temp.0.join("base.glb"), &glb).unwrap();
        std::fs::write(temp.0.join("proof.lod"), &archive).unwrap();
        std::fs::write(
            temp.0.join("mesh.vmodel"),
            br#"{"version":1,"base":"base.glb","certificate":"proof.lod"}"#,
        )
        .unwrap();
        let source = SourcePath::new("mesh.vmodel").unwrap();
        let provider = FileInputs::new(&temp.0).unwrap();
        let load_asset = || load(&source, &provider, &mut ImportInputs::new(8, 256 * 1024));
        let asset = load_asset().unwrap();
        let model = asset.animated.as_ref().unwrap();
        assert!(model.has_morph());
        let lod = asset.skinned_lod.as_ref().unwrap();
        assert_eq!(lod.morph_weight_bounds(), Some(&[1.0_f32][..]));
        assert_eq!(
            lod.morph_targets().unwrap()[0].name.as_ref(),
            "node1.weight0"
        );
        let palette = model.skin_matrices(&model.skeleton.bind_pose()).unwrap();
        let prepared = lod.prepare_morph(&palette, Mat4::IDENTITY, &[0.5]).unwrap();
        assert_eq!(prepared.positions()[3], [0.0, 1.5, 0.0]);
        // Whole-asset publication checkpoints preserve the morph delta basis,
        // weight bounds and certified envelope.
        let whole_limits = asset_checkpoint::EditorAssetCheckpointLimits::default();
        let whole = asset_checkpoint::EditorAssetCheckpoint::capture(
            &[std::sync::Arc::new(asset.clone())],
            whole_limits,
        )
        .unwrap();
        let restored = asset_checkpoint::EditorAssetCheckpoint::from_bytes(
            &whole.to_bytes(whole_limits).unwrap(),
            whole_limits,
        )
        .unwrap()
        .prepare(whole_limits)
        .unwrap();
        let restored_lod = restored[0].skinned_lod.as_ref().unwrap();
        assert_eq!(
            restored_lod.morph_targets(),
            asset.skinned_lod.as_ref().unwrap().morph_targets()
        );
        assert_eq!(
            restored_lod
                .prepare_morph(&palette, Mat4::IDENTITY, &[0.5])
                .unwrap()
                .positions(),
            prepared.positions()
        );

        // A bound tighter than the authored default still imports; runtime must
        // fall back to base geometry for uncertified weights.
        std::fs::write(temp.0.join("proof.lod"), morph_archive_for(&glb, 0.25)).unwrap();
        assert!(load_asset().is_ok());

        // A legacy static archive cannot certify a morph base.
        std::fs::write(temp.0.join("proof.lod"), legacy_skinned_archive()).unwrap();
        let error = load_asset().unwrap_err().to_string();
        assert!(error.contains("skeletal LOD verification"), "{error}");

        // A tampered delta basis no longer matches the model morph source.
        let mut tampered = archive.clone();
        let end = tampered.len();
        tampered[end - 8..end - 4].copy_from_slice(&2.0_f32.to_bits().to_le_bytes());
        std::fs::write(temp.0.join("proof.lod"), &tampered).unwrap();
        let error = load_asset().unwrap_err().to_string();
        assert!(error.contains("skeletal LOD verification"), "{error}");

        // A morph archive cannot bind to a non-morph base.
        std::fs::write(temp.0.join("base.glb"), skinned_glb_fixture(false, 0.0)).unwrap();
        std::fs::write(temp.0.join("proof.lod"), &archive).unwrap();
        let error = load_asset().unwrap_err().to_string();
        assert!(error.contains("skeletal LOD verification"), "{error}");
    }

    #[test]
    fn model_import_texture_wrap_roundtrips_and_rejects_unknown() {
        let json = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"texture_wrap":"repeat","texture_anisotropy":8}"#;
        let config = ModelImportConfig::from_json(json).unwrap();
        assert_eq!(config.texture_wrap, TextureWrap::Repeat);
        assert_eq!(config.texture_anisotropy, 8);
        let invalid = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"texture_wrap":"bogus"}"#;
        assert!(ModelImportConfig::from_json(invalid).is_err());
    }

    #[test]
    fn model_import_anisotropy_validation() {
        let base = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true}"#;
        assert!(ModelImportConfig::from_json(base).is_ok());
        let too_high = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":false,"texture_mips":true,"texture_anisotropy":8}"#;
        assert!(ModelImportConfig::from_json(too_high).is_err());
        let zero = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"texture_anisotropy":0}"#;
        assert!(ModelImportConfig::from_json(zero).is_err());
    }
    #[test]
    fn model_import_calculate_normals_generates_authored_normals() {
        let raw = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"normals":"calculate"}"#;
        let config = ModelImportConfig::from_json(raw).unwrap();
        assert_eq!(config.normals, NormalImportMode::Calculate);
        let vertices = vec![
            voxy_render::SceneVertex {
                position: [0.0, 0.0, 0.0],
                uv: [0.0, 0.0],
                color: [1.0; 4],
            },
            voxy_render::SceneVertex {
                position: [1.0, 0.0, 0.0],
                uv: [1.0, 0.0],
                color: [1.0; 4],
            },
            voxy_render::SceneVertex {
                position: [0.0, 1.0, 0.0],
                uv: [0.0, 1.0],
                color: [1.0; 4],
            },
        ];
        let mesh = SceneMesh::new(vertices, vec![0, 1, 2]).unwrap();
        let calculated = config.static_mesh(&mesh).unwrap();
        assert!(calculated.authored_normals().is_some());
    }
}

#[cfg(test)]
pub(crate) fn mixed_material_gltf(
    names: &[String],
    sampler_for: impl Fn(usize) -> usize,
) -> (serde_json::Value, Vec<u8>) {
    let mut bytes = Vec::new();
    for value in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend([0u16, 1, 2].iter().flat_map(|index| index.to_le_bytes()));
    bytes.extend([0u8, 0]);
    for value in [0f32, 0., 1., 0., 0., 1.] {
        bytes.extend(value.to_le_bytes());
    }
    let mut materials = Vec::new();
    let mut meshes = Vec::new();
    let mut nodes = vec![serde_json::json!({
        "name": "root",
        "children": (1..=names.len()).collect::<Vec<_>>()
    })];
    for (index, name) in names.iter().enumerate() {
        let sampler = sampler_for(index);
        materials.push(serde_json::json!({
            "name": name,
            "pbrMetallicRoughness": {"baseColorTexture": {"index": sampler}}
        }));
        meshes.push(serde_json::json!({
            "primitives": [{
                "attributes": {"POSITION": 0, "TEXCOORD_0": 2},
                "indices": 1,
                "material": index
            }]
        }));
        nodes.push(serde_json::json!({"name": format!("node{index:03}"), "mesh": index}));
    }
    let document = serde_json::json!({
        "asset": {"version": "2.0"},
        "buffers": [{"uri": "plant.bin", "byteLength": 68}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 36},
            {"buffer": 0, "byteOffset": 36, "byteLength": 6},
            {"buffer": 0, "byteOffset": 44, "byteLength": 24}
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
             "min": [0, 0, 0], "max": [1, 1, 0]},
            {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"},
            {"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2"}
        ],
        "images": [{"uri": "tint.png"}],
        "samplers": [
            {"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497},
            {"magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071},
            {"magFilter": 9728, "minFilter": 9728, "wrapS": 10497, "wrapT": 10497},
            {"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}
        ],
        "textures": [
            {"sampler": 0, "source": 0},
            {"sampler": 1, "source": 0},
            {"sampler": 2, "source": 0},
            {"sampler": 3, "source": 0}
        ],
        "materials": materials,
        "meshes": meshes,
        "nodes": nodes,
        "scenes": [{"nodes": [0]}],
        "scene": 0
    });
    (document, bytes)
}

#[cfg(test)]
mod material_override_tests {
    use super::*;
    use std::fmt::Write as _;
    use voxy_model::{
        DEFAULT_MATERIAL_KEY, MAX_MATERIAL_OVERRIDES, MaterialOverrides, MaterialTextureSettings,
    };

    const TINT_PNG: &[u8] = include_bytes!("../../voxy_render/examples/assets/tint.png");

    fn static_multi_material_gltf() -> (serde_json::Value, Vec<u8>) {
        let mut bytes = Vec::new();
        for value in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend([0u16, 1, 2].iter().flat_map(|index| index.to_le_bytes()));
        bytes.extend([0u8, 0]);
        for value in [0f32, 0., 1., 0., 0., 1.] {
            bytes.extend(value.to_le_bytes());
        }
        assert_eq!(bytes.len(), 68);
        let primitive = |material: Option<u8>| {
            let mut value = serde_json::json!({
                "attributes": {"POSITION": 0, "TEXCOORD_0": 2},
                "indices": 1
            });
            if let Some(material) = material {
                value["material"] = material.into();
            }
            value
        };
        let mesh = |material: Option<u8>| serde_json::json!({"primitives": [primitive(material)]});
        let document = serde_json::json!({
            "asset": {"version": "2.0"},
            "buffers": [{"uri": "plant.bin", "byteLength": 68}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 36},
                {"buffer": 0, "byteOffset": 36, "byteLength": 6},
                {"buffer": 0, "byteOffset": 44, "byteLength": 24}
            ],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                 "min": [0, 0, 0], "max": [1, 1, 0]},
                {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"},
                {"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2"}
            ],
            "images": [{"uri": "tint.png"}],
            "samplers": [
                {"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}
            ],
            "textures": [{"sampler": 0, "source": 0}],
            "materials": [
                {"name": "  Bark  ", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}},
                {"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}},
                {"name": "Trunk", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}
            ],
            "meshes": [mesh(Some(0)), mesh(Some(1)), mesh(Some(2)), mesh(None)],
            "nodes": [
                {"name": "root", "children": [1, 2, 3, 4]},
                {"name": "bark", "mesh": 0},
                {"name": "unnamed", "mesh": 1},
                {"name": "trunk", "mesh": 2},
                {"name": "plain", "mesh": 3}
            ],
            "scenes": [{"nodes": [0]}],
            "scene": 0
        });
        (document, bytes)
    }

    fn load_static_document(
        document: &serde_json::Value,
        bin: &[u8],
        sidecar: Option<&[u8]>,
    ) -> Result<EditorAsset, EditorError> {
        let gltf = serde_json::to_vec(document).unwrap();
        let bin = bin.to_vec();
        let sidecar = sidecar.map(<[u8]>::to_vec);
        let read = |id: &AssetId, limit: usize| -> Result<Option<Vec<u8>>, String> {
            let bytes = match id.0.as_str() {
                "plant.gltf" => gltf.clone(),
                "plant.bin" => bin.clone(),
                "tint.png" => TINT_PNG.to_vec(),
                "plant.gltf.import.json" => sidecar.clone().unwrap_or_default(),
                _ => return Ok(None),
            };
            if bytes.len() > limit {
                return Err("test read budget exceeded".into());
            }
            Ok(Some(bytes))
        };
        let read = |id: &AssetId, limit: usize| {
            if id.0 == "plant.gltf.import.json" && sidecar.is_none() {
                return Ok(None);
            }
            read(id, limit)
        };
        let source = SourcePath::new("plant.gltf").unwrap();
        let mut inputs = ImportInputs::new(8, 1024 * 1024);
        load_from(&source, &read, &mut inputs)
    }

    fn load_static(sidecar: Option<&[u8]>) -> Result<EditorAsset, EditorError> {
        let (document, bin) = static_multi_material_gltf();
        load_static_document(&document, &bin, sidecar)
    }

    fn sidecar_config() -> ModelImportConfig {
        let mut cfg = ModelImportConfig {
            texture_linear: true,
            texture_mips: true,
            texture_wrap: voxy_render::TextureWrap::Repeat,
            texture_anisotropy: 1,
            ..Default::default()
        };
        cfg.materials
            .insert(
                "Bark",
                MaterialTextureSettings {
                    texture_linear: Some(true),
                    texture_mips: Some(true),
                    texture_wrap: Some(voxy_render::TextureWrap::Mirror),
                    texture_anisotropy: Some(4),
                },
            )
            .unwrap();
        cfg.materials
            .insert(
                "material#1",
                MaterialTextureSettings {
                    texture_linear: Some(false),
                    texture_mips: Some(false),
                    texture_wrap: None,
                    texture_anisotropy: None,
                },
            )
            .unwrap();
        cfg
    }

    /// Editor Play side of the parity fixture; the native standalone loader asserts
    /// the same table in `parity_static_loader_matches_editor_play_per_material_table`.
    #[test]
    fn per_material_overrides_apply_to_static_nodes_and_unlisted_keep_model_wide() {
        let cfg = sidecar_config();
        cfg.validate().unwrap();
        let sidecar = serde_json::to_vec(&cfg).unwrap();
        let asset = load_static(Some(&sidecar)).unwrap();
        assert_eq!(
            asset.material_keys(),
            ["Bark", "Trunk", "material#1", "material#default"]
        );
        let node = |name: &str| {
            asset
                .nodes
                .iter()
                .find(|node| node.name == name)
                .unwrap_or_else(|| panic!("missing node {name}"))
        };
        let bark = node("bark");
        assert_eq!(bark.material, "Bark");
        assert_eq!(bark.image, Some(0));
        assert_eq!(
            bark.sampling,
            voxy_render::TextureSampling {
                wrap_u: voxy_render::TextureWrap::Mirror,
                wrap_v: voxy_render::TextureWrap::Mirror,
                min_filter: voxy_render::TextureFilter::Linear,
                mag_filter: voxy_render::TextureFilter::Linear,
                mipmap_filter: Some(voxy_render::TextureFilter::Linear),
                anisotropy: 4,
            }
        );
        assert!(bark.use_mips);
        let unnamed = node("unnamed");
        assert_eq!(unnamed.material, "material#1");
        assert_eq!(
            unnamed.sampling,
            voxy_render::TextureSampling {
                wrap_u: voxy_render::TextureWrap::Repeat,
                wrap_v: voxy_render::TextureWrap::Repeat,
                min_filter: voxy_render::TextureFilter::Nearest,
                mag_filter: voxy_render::TextureFilter::Nearest,
                mipmap_filter: Some(voxy_render::TextureFilter::Nearest),
                anisotropy: 1,
            }
        );
        assert!(!unnamed.use_mips);
        for name in ["trunk", "plain", "root"] {
            let node = node(name);
            assert_eq!(node.sampling, cfg.sampling(), "unlisted node {name}");
            assert_eq!(node.use_mips, cfg.texture_mips, "unlisted node {name}");
        }
        assert_eq!(node("trunk").material, "Trunk");
        assert_eq!(node("plain").material, DEFAULT_MATERIAL_KEY);
        // Texture-only overrides never transform the static mesh or node offsets.
        let raw = load_static(None).unwrap();
        assert_eq!(asset.mesh.vertices(), raw.mesh.vertices());
        assert_eq!(asset.mesh.indices(), raw.mesh.indices());
        for (applied, original) in asset.nodes.iter().zip(&raw.nodes) {
            assert_eq!(applied.local, original.local);
            match (&applied.mesh, &original.mesh) {
                (Some(applied), Some(original)) => {
                    assert_eq!(applied.vertices(), original.vertices());
                    assert_eq!(applied.indices(), original.indices());
                }
                (None, None) => {}
                _ => panic!("node mesh presence changed for {}", applied.name),
            }
            assert_eq!(applied.material, original.material);
        }
    }

    #[test]
    fn legacy_sidecar_without_materials_keeps_model_wide_sampling_and_keys() {
        let legacy = br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":false,"texture_mips":false,"texture_wrap":"repeat","texture_anisotropy":1}"#;
        let asset = load_static(Some(legacy)).unwrap();
        assert_eq!(
            asset.material_keys(),
            ["Bark", "Trunk", "material#1", "material#default"]
        );
        for node in &asset.nodes {
            assert_eq!(
                node.sampling,
                voxy_render::TextureSampling {
                    wrap_u: voxy_render::TextureWrap::Repeat,
                    wrap_v: voxy_render::TextureWrap::Repeat,
                    min_filter: voxy_render::TextureFilter::Nearest,
                    mag_filter: voxy_render::TextureFilter::Nearest,
                    mipmap_filter: Some(voxy_render::TextureFilter::Nearest),
                    anisotropy: 1,
                }
            );
            assert!(!node.use_mips);
        }
    }

    #[test]
    fn invalid_per_material_sidecars_reject_before_publishing_asset() {
        let cases = [
            br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"bad/key":{"texture_wrap":"repeat"}}}"#.to_vec(),
            br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"Bark":{"texture_anisotropy":17}}}"#.to_vec(),
            br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"Bark":{"texture_anisotropy":4,"texture_linear":false}}}"#.to_vec(),
            br#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"Bark":{"texture_swizzle":true}}}"#.to_vec(),
        ];
        for case in cases {
            assert!(load_static(Some(&case)).is_err());
        }
        let mut overrides = MaterialOverrides::default();
        for index in 0..MAX_MATERIAL_OVERRIDES {
            overrides
                .insert(
                    &format!("material#{index}"),
                    MaterialTextureSettings::default(),
                )
                .unwrap();
        }
        assert!(
            overrides
                .insert("material#32", MaterialTextureSettings::default())
                .is_err()
        );
        // An oversized JSON map is rejected while parsing, before material count bounds.
        let mut raw = String::from(
            r#"{"version":1,"uniform_scale":1.0,"swap_yz":false,"flip_v":false,"texture_linear":true,"texture_mips":true,"materials":{"#,
        );
        for index in 0..=MAX_MATERIAL_OVERRIDES {
            if index > 0 {
                raw.push(',');
            }
            write!(raw, r#""material#{index}":{{}}"#).unwrap();
        }
        raw.push_str("}}");
        assert!(raw.len() < voxy_model::MAX_IMPORT_CONFIG_BYTES);
        assert!(load_static(Some(raw.as_bytes())).is_err());
        // Material entry count beyond 32 is rejected by validation even if all keys are valid.
        let mut cfg = ModelImportConfig::default();
        for index in 0..MAX_MATERIAL_OVERRIDES {
            cfg.materials
                .insert(
                    &format!("material#{index}"),
                    MaterialTextureSettings {
                        texture_wrap: Some(voxy_render::TextureWrap::Mirror),
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        assert!(
            cfg.materials
                .insert("overflow", MaterialTextureSettings::default())
                .is_err()
        );
        assert_eq!(cfg.materials.len(), MAX_MATERIAL_OVERRIDES);
        cfg.validate().unwrap();
    }

    #[test]
    fn obj_reports_default_material_and_keeps_geometry() {
        let obj = b"v 0 0 0\nv 1 0 0\nv 0 1 0\nvt 0 0\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\n";
        let mut cfg = ModelImportConfig::default();
        cfg.materials
            .insert(
                DEFAULT_MATERIAL_KEY,
                MaterialTextureSettings {
                    texture_wrap: Some(voxy_render::TextureWrap::Mirror),
                    ..Default::default()
                },
            )
            .unwrap();
        let sidecar = serde_json::to_vec(&cfg).unwrap();
        let read = |id: &AssetId, limit: usize| -> Result<Option<Vec<u8>>, String> {
            let bytes = match id.0.as_str() {
                "part.obj" => obj.to_vec(),
                "part.obj.import.json" => sidecar.clone(),
                _ => return Ok(None),
            };
            if bytes.len() > limit {
                return Err("test read budget exceeded".into());
            }
            Ok(Some(bytes))
        };
        let source = SourcePath::new("part.obj").unwrap();
        let mut inputs = ImportInputs::new(4, 4096);
        let asset = load_from(&source, &read, &mut inputs).unwrap();
        assert!(asset.nodes.is_empty());
        assert_eq!(asset.material_keys(), [DEFAULT_MATERIAL_KEY]);
        assert_eq!(asset.mesh.vertices().len(), 3);
        assert_eq!(asset.mesh.indices(), [0, 1, 2]);
    }

    #[test]
    fn model_defaults_capture_distinct_samplers_per_material() {
        let (mut document, bin) = static_multi_material_gltf();
        document["samplers"] = serde_json::json!([
            {"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497},
            {"magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071}
        ]);
        document["textures"] = serde_json::json!([
            {"sampler": 0, "source": 0},
            {"sampler": 1, "source": 0}
        ]);
        document["materials"][1]["pbrMetallicRoughness"]["baseColorTexture"]["index"] = 1.into();
        let asset = load_static_document(&document, &bin, None).unwrap();
        let fields = crate::audio_settings::ModelFields::for_asset(&asset).unwrap();
        assert!(fields.allows(7));
        assert_eq!(fields.material_count(), 4);
        assert_eq!(
            fields.material_keys().collect::<Vec<_>>(),
            ["Bark", "Trunk", "material#1", "material#default"]
        );
        assert_eq!(fields.selected_index(), 0);
        assert_eq!(
            fields.with_selected(2).selected_material(),
            Some((2, "Trunk"))
        );
        assert_eq!(fields.with_selected(99).selected_index(), 0);
        let defaults = crate::audio_settings::model_defaults(&asset);
        assert!(defaults.texture_linear && defaults.texture_mips);
        assert_eq!(defaults.texture_wrap, voxy_render::TextureWrap::Clamp);
        assert_eq!(defaults.texture_anisotropy, 1);
        assert_eq!(defaults.materials.len(), 3);
        let repeat = MaterialTextureSettings {
            texture_wrap: Some(voxy_render::TextureWrap::Repeat),
            ..Default::default()
        };
        assert_eq!(defaults.materials.get("Bark"), Some(&repeat));
        assert_eq!(defaults.materials.get("Trunk"), Some(&repeat));
        let clamp = MaterialTextureSettings {
            texture_linear: Some(false),
            texture_mips: Some(false),
            ..Default::default()
        };
        assert_eq!(defaults.materials.get("material#1"), Some(&clamp));
        let bark = defaults.resolve_material("Bark");
        assert!(bark.texture_linear && bark.texture_mips);
        assert_eq!(bark.texture_wrap, voxy_render::TextureWrap::Repeat);
        assert_eq!(bark.texture_anisotropy, 1);
        let nearest = defaults.resolve_material("material#1");
        assert!(!nearest.texture_linear && !nearest.texture_mips);
        assert_eq!(nearest.texture_wrap, voxy_render::TextureWrap::Clamp);
        defaults.validate().unwrap();
        // A uniform sampler setup remains model-wide, preserving legacy defaults.
        let (document, bin) = static_multi_material_gltf();
        let asset = load_static_document(&document, &bin, None).unwrap();
        let defaults = crate::audio_settings::model_defaults(&asset);
        assert_eq!(defaults.texture_wrap, voxy_render::TextureWrap::Repeat);
        assert!(defaults.materials.is_empty());
    }

    #[test]
    fn editor_material_selector_is_bounded_to_32_keys() {
        let (mut document, bin) = static_multi_material_gltf();
        let mut materials = Vec::new();
        let mut meshes = Vec::new();
        let mut nodes = vec![serde_json::json!({
            "name": "root",
            "children": (1..=34).collect::<Vec<_>>()
        })];
        for index in 0..34 {
            materials.push(serde_json::json!({
                "name": format!("m{index:02}"),
                "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}
            }));
            meshes.push(serde_json::json!({
                "primitives": [{
                    "attributes": {"POSITION": 0, "TEXCOORD_0": 2},
                    "indices": 1,
                    "material": index
                }]
            }));
            nodes.push(serde_json::json!({
                "name": format!("node{index:02}"),
                "mesh": index
            }));
        }
        document["materials"] = serde_json::Value::Array(materials);
        document["meshes"] = serde_json::Value::Array(meshes);
        document["nodes"] = serde_json::Value::Array(nodes);
        let asset = load_static_document(&document, &bin, None).unwrap();
        assert_eq!(asset.material_keys().len(), 34);
        let fields = crate::audio_settings::ModelFields::for_asset(&asset).unwrap();
        assert_eq!(fields.material_count(), 32);
        assert_eq!(fields.material_keys().next(), Some("m00"));
        assert_eq!(fields.material_keys().last(), Some("m31"));
        assert!(fields.allows(7));
    }

    #[test]
    fn model_defaults_caps_inferred_overrides_within_sidecar_budget() {
        let load = |names: &[String], sampler: fn(usize) -> usize| {
            let (document, bin) = mixed_material_gltf(names, sampler);
            load_static_document(&document, &bin, None).unwrap()
        };
        let headroom = crate::audio_settings::MODEL_DEFAULTS_HEADROOM;
        // 28 short keys needing three differing fields each (plus one material whose
        // sampler equals the model-wide default, making bindings non-uniform): full
        // four-field entries were 4177 bytes, while relative fields and budget
        // headroom keep the inferred config valid.
        let short29: Vec<String> = (0..29).map(|i| format!("m{i:02}")).collect();
        let asset = load(&short29, |i| if i == 0 { 3 } else { 2 });
        let defaults = crate::audio_settings::model_defaults(&asset);
        assert_eq!(defaults.materials.len(), 28);
        assert!(defaults.materials.get("m00").is_none());
        defaults.validate().unwrap();
        assert!(
            serde_json::to_vec_pretty(&defaults).unwrap().len()
                <= voxy_model::MAX_IMPORT_CONFIG_BYTES - headroom
        );
        assert_eq!(
            defaults.materials.get("m01"),
            Some(&MaterialTextureSettings {
                texture_linear: Some(false),
                texture_mips: Some(false),
                texture_wrap: Some(voxy_render::TextureWrap::Repeat),
                texture_anisotropy: None,
            })
        );
        // 40 alternating short-key materials cap at 32 entries and stay valid.
        let short40: Vec<String> = (0..40).map(|i| format!("m{i:02}")).collect();
        let asset = load(&short40, |i| i % 2);
        let defaults = crate::audio_settings::model_defaults(&asset);
        assert_eq!(defaults.materials.len(), 32);
        assert_eq!(defaults.materials.keys().next(), Some("m00"));
        assert_eq!(defaults.materials.keys().last(), Some("m31"));
        defaults.validate().unwrap();
        assert_eq!(crate::audio_settings::model_defaults(&asset), defaults);
        // 40 long 64-byte keys with three differing fields stop on pretty byte budget
        // before reaching the entry bound.
        let long40: Vec<String> = (0..40)
            .map(|i| format!("{}{i:02}", "k".repeat(62)))
            .collect();
        let asset = load(&long40, |i| if i == 39 { 3 } else { 2 });
        let defaults = crate::audio_settings::model_defaults(&asset);
        let count = defaults.materials.len();
        assert!(
            count > 0 && count < 32,
            "expected byte-budget cap, got {count}"
        );
        assert_eq!(
            defaults.materials.keys().collect::<Vec<_>>(),
            long40[..count]
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        defaults.validate().unwrap();
        let pretty = serde_json::to_vec_pretty(&defaults).unwrap();
        assert!(pretty.len() <= voxy_model::MAX_IMPORT_CONFIG_BYTES - headroom);
        // The first omitted material would exceed the reserved budget.
        let mut candidate = defaults;
        candidate
            .materials
            .insert(
                &long40[count],
                MaterialTextureSettings {
                    texture_linear: Some(false),
                    texture_mips: Some(false),
                    texture_wrap: Some(voxy_render::TextureWrap::Repeat),
                    texture_anisotropy: None,
                },
            )
            .unwrap();
        assert!(
            serde_json::to_vec_pretty(&candidate).unwrap().len()
                > voxy_model::MAX_IMPORT_CONFIG_BYTES - headroom
        );
        assert_eq!(crate::audio_settings::model_defaults(&asset), defaults);
    }
}
