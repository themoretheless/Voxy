//! `.vmodel` recipe and certified static/skinned LOD import for the standalone player.
//!
//! The recipe and certificate validation mirrors the editor importer so a model
//! certified in the editor renders with the same error bounds in a packaged game.
use super::load_optional_model_sidecar;
use super::store::ReadSource;
use glam::Mat4;
use std::collections::BTreeMap;
use std::sync::Arc;
use voxy_assets::SourcePath;
use voxy_model::{
    ImportedGltf, ImportedNode, LodModelRecipe, ModelAsset, ModelGeometry, ModelImportConfig,
    ModelLimits, StaticTextureBinding, import_project_gltf, recipe_texture_binding,
    static_texture_binding,
};
use voxy_render::{
    CertifiedLodIndexSet, ImageAsset, ImageLimits, LodArchiveLimits, ObjAsset, ObjLimits,
    SceneMesh, SceneRenderer, SkinnedLodMesh, TextureSampling,
};

/// Per-source bound shared with the editor importer (`import::SOURCE_BYTES`).
pub(crate) const SOURCE_BYTES: usize = 16 * 1024 * 1024;
/// Versioned recipe byte budget shared with the editor importer.
#[cfg(test)]
pub(crate) const MAX_RECIPE_BYTES: usize = voxy_model::MAX_LOD_RECIPE_BYTES;
/// Limits shared with the editor importer for static certified archives.
pub(crate) const LOD_ARCHIVE_LIMITS: LodArchiveLimits = LodArchiveLimits {
    bytes: 16 * 1024 * 1024,
    positions: 65_536,
    levels: 8,
    indices: 1_572_864,
    cells: 262_144,
};
/// Limits shared with the editor importer for morph-aware certified archives.
pub(crate) const LOD_MORPH_ARCHIVE_LIMITS: voxy_render::MorphLodArchiveLimits =
    voxy_render::MorphLodArchiveLimits {
        bytes: 16 * 1024 * 1024,
        positions: 65_536,
        levels: 8,
        indices: 1_572_864,
        cells: 262_144,
        morphs: 256,
        morph_vectors: 1_500_000,
    };
/// OBJ limits shared with the editor importer for LOD base meshes.
const OBJ_LIMITS: ObjLimits = ObjLimits {
    source_bytes: SOURCE_BYTES,
    attributes: 65_536,
    vertices: 65_536,
    triangles: 65_536,
};
/// Animated model limits shared with the standalone skin loader and editor.
const SKIN_MODEL_LIMITS: ModelLimits = ModelLimits {
    bytes: 32 * 1024 * 1024,
    vertices: 65_536,
    indices: 196_608,
    keys: 65_536,
};

/// A decoded texture binding attached to a certified static model or part.
#[derive(Debug)]
pub(crate) struct LoadedLodTexture {
    pub image: ImageAsset,
    pub sampling: TextureSampling,
    pub use_mips: bool,
}

/// A validated static LOD base: post-sidecar combined mesh, certified index
/// variants, optional glTF nodes/images for imported-part selection, optional
/// whole-model texture binding and optional per-part static certificates.
#[derive(Debug)]
pub(crate) struct StaticLodAsset {
    pub mesh: SceneMesh,
    pub artifact: Arc<CertifiedLodIndexSet>,
    pub nodes: Vec<ImportedNode>,
    pub images: Vec<ImageAsset>,
    pub from_gltf: bool,
    /// Whole-model texture bound to every certified level and static fallback.
    pub texture: Option<LoadedLodTexture>,
    /// Per-node static certificates selected by `editor.model-part.v1`.
    pub part_lods: BTreeMap<u32, Arc<CertifiedLodIndexSet>>,
    /// Optional per-part texture overrides; otherwise the node's base binding.
    pub part_textures: BTreeMap<u32, LoadedLodTexture>,
    /// Multiple/mixed base textures without an explicit recipe `texture`: the
    /// whole model renders grouped base per-node draws (no certified LOD).
    pub multi_material: bool,
    /// Boxed so the static LOD enum variant does not inline the fixed-capacity config.
    pub sidecar: Option<Box<ModelImportConfig>>,
}

impl StaticLodAsset {
    pub(super) fn pixel_bytes(&self) -> usize {
        self.images
            .iter()
            .chain(self.texture.iter().map(|texture| &texture.image))
            .chain(self.part_textures.values().map(|texture| &texture.image))
            .map(|image| image.rgba().len())
            .sum()
    }
}

/// A validated skinned LOD base: decoded animated model and certified variants.
#[derive(Debug)]
pub(crate) struct SkinnedLodAsset {
    pub model: Arc<ModelAsset>,
    pub lod: Arc<SkinnedLodMesh>,
    pub images: Vec<ImageAsset>,
}

/// One `.vmodel` recipe resolved to either static or skinned certified LOD.
#[derive(Debug)]
pub(crate) enum LoadedLodModel {
    Static(Box<StaticLodAsset>),
    Skinned(SkinnedLodAsset),
}

struct BaseAsset {
    mesh: SceneMesh,
    nodes: Vec<ImportedNode>,
    images: Vec<ImageAsset>,
    from_gltf: bool,
}

enum LoadedBase {
    Static(BaseAsset),
    Animated {
        model: ModelAsset,
        images: Vec<ImageAsset>,
    },
}

struct ResolvedPartRecipe {
    node: u32,
    certificate_source: SourcePath,
    texture_source: Option<SourcePath>,
}

struct RecipeContext {
    base_source: SourcePath,
    certificate_source: SourcePath,
    texture_source: Option<SourcePath>,
    parts: Vec<ResolvedPartRecipe>,
    sidecar: Option<ModelImportConfig>,
}

fn extension(source: &SourcePath) -> String {
    std::path::Path::new(source.as_str())
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn load_base(provider: &impl ReadSource, base_source: &SourcePath) -> Result<LoadedBase, String> {
    let extension = extension(base_source);
    if !matches!(extension.as_str(), "obj" | "gltf" | "glb") {
        return Err("certified LOD model base must be OBJ, glTF or GLB".into());
    }
    // The base's own sidecar participates in the editor import closure and is
    // applied before certificate identity is checked, exactly as `import::load`.
    let sidecar = load_optional_model_sidecar(provider, base_source)?;
    let raw = provider.read(&base_source.observation_id(), SOURCE_BYTES)?;
    if extension == "obj" {
        let text = std::str::from_utf8(&raw).map_err(|error| format!("LOD base OBJ: {error}"))?;
        let obj =
            ObjAsset::parse(text, OBJ_LIMITS).map_err(|error| format!("LOD base OBJ: {error}"))?;
        let mesh = apply_static_sidecar(obj.mesh, sidecar)?;
        return Ok(LoadedBase::Static(BaseAsset {
            mesh,
            nodes: Vec::new(),
            images: Vec::new(),
            from_gltf: false,
        }));
    }
    let imported = import_project_gltf::<Box<dyn std::error::Error>>(&raw, |uri| {
        let sibling = base_source
            .sibling(uri)
            .map_err(|error| format!("LOD base glTF dependency {uri}: {error}"))?;
        Ok(provider.read(&sibling.observation_id(), SOURCE_BYTES)?)
    })
    .map_err(|error| format!("LOD base glTF: {error}"))?;
    match imported {
        ImportedGltf::Static {
            mesh,
            mut nodes,
            images,
        } => {
            let mut base = BaseAsset {
                mesh,
                nodes: Vec::new(),
                images,
                from_gltf: true,
            };
            if let Some(cfg) = sidecar {
                // Mirror `import::apply_model_import_config` on a static glTF asset:
                // the combined mesh and each node mesh/offset see the same transform,
                // while node texture sampling resolves per material key.
                base.mesh = cfg
                    .static_mesh(&base.mesh)
                    .map_err(|error| format!("LOD base sidecar: {error}"))?;
                for node in &mut nodes {
                    node.local.translation = cfg.translation(node.local.translation);
                    if let Some(mesh) = &node.mesh {
                        node.mesh = Some(
                            cfg.static_mesh(mesh)
                                .map_err(|error| format!("LOD base sidecar: {error}"))?,
                        );
                    }
                }
                cfg.apply_to_nodes(&mut nodes);
            }
            base.nodes = nodes;
            Ok(LoadedBase::Static(base))
        }
        ImportedGltf::Animated { buffers, images } => {
            let refs: Vec<_> = buffers.iter().map(Vec::as_slice).collect();
            let mut model = ModelAsset::parse_animated(&raw, &refs, SKIN_MODEL_LIMITS)
                .map_err(|error| format!("animated model import: {error}"))?;
            if model.primitives.len() > 128 {
                return Err("animated primitive budget exceeded".into());
            }
            if let Some(cfg) = sidecar {
                apply_texture_sidecar(&mut model, cfg);
            }
            Ok(LoadedBase::Animated { model, images })
        }
    }
}

fn apply_static_sidecar(
    mesh: SceneMesh,
    sidecar: Option<ModelImportConfig>,
) -> Result<SceneMesh, String> {
    match sidecar {
        Some(cfg) => cfg
            .static_mesh(&mesh)
            .map_err(|error| format!("LOD base sidecar: {error}")),
        None => Ok(mesh),
    }
}

fn apply_texture_sidecar(model: &mut ModelAsset, cfg: ModelImportConfig) {
    cfg.apply_to_primitives(&mut model.primitives);
}

fn load_recipe_context(
    provider: &impl ReadSource,
    source: &SourcePath,
) -> Result<RecipeContext, String> {
    // `import::load_from` observes the recipe-source sidecar before decoding the
    // recipe. Certified base geometry is never transformed by it; glTF parts and
    // animated materials use its texture sampling settings like the editor.
    let sidecar = load_optional_model_sidecar(provider, source)?;
    let recipe_bytes = provider.read(&source.observation_id(), SOURCE_BYTES)?;
    let recipe = LodModelRecipe::parse(&recipe_bytes)?;
    let base_source = source
        .sibling(&recipe.base)
        .map_err(|error| format!("model recipe base: {error}"))?;
    if !matches!(extension(&base_source).as_str(), "obj" | "gltf" | "glb") {
        return Err("certified LOD model base must be OBJ, glTF or GLB".into());
    }
    let certificate_source = source
        .sibling(&recipe.certificate)
        .map_err(|error| format!("model recipe certificate: {error}"))?;
    let texture_source = recipe
        .texture
        .map(|path| {
            source
                .sibling(&path)
                .map_err(|error| format!("model recipe texture: {error}"))
        })
        .transpose()?;
    let mut parts = Vec::with_capacity(recipe.parts.len());
    for part in &recipe.parts {
        let certificate_source = source
            .sibling(&part.certificate)
            .map_err(|error| format!("model recipe part {} certificate: {error}", part.node))?;
        let texture_source = part
            .texture
            .as_deref()
            .map(|path| {
                source
                    .sibling(path)
                    .map_err(|error| format!("model recipe part {} texture: {error}", part.node))
            })
            .transpose()?;
        parts.push(ResolvedPartRecipe {
            node: part.node,
            certificate_source,
            texture_source,
        });
    }
    Ok(RecipeContext {
        base_source,
        certificate_source,
        texture_source,
        parts,
        sidecar,
    })
}

fn read_recipe_texture(
    provider: &impl ReadSource,
    source: &SourcePath,
    sidecar: Option<&ModelImportConfig>,
) -> Result<LoadedLodTexture, String> {
    let bytes = provider
        .read(&source.observation_id(), SOURCE_BYTES)
        .map_err(|error| format!("model texture {}: {error}", source.as_str()))?;
    let image = ImageAsset::decode(&bytes, ImageLimits::default())
        .map_err(|error| format!("model texture {}: {error}", source.as_str()))?;
    let binding = recipe_texture_binding(sidecar, 0);
    Ok(LoadedLodTexture {
        image,
        sampling: binding.sampling,
        use_mips: binding.use_mips,
    })
}

fn finish_static_asset(
    provider: &impl ReadSource,
    context: RecipeContext,
    base: BaseAsset,
) -> Result<StaticLodAsset, String> {
    let certificate = provider.read(&context.certificate_source.observation_id(), SOURCE_BYTES)?;
    let artifact = voxy_render::decode_lod_archive(&certificate, LOD_ARCHIVE_LIMITS)
        .map_err(|error| format!("LOD certificate verification: {error:?}"))?;
    SceneRenderer::certified_lod_mesh_allocation_bytes(&base.mesh, &artifact)
        .map_err(|error| format!("LOD base identity: {error:?}"))?;
    let mut part_lods = BTreeMap::new();
    let mut part_textures = BTreeMap::new();
    if !context.parts.is_empty() && !base.from_gltf {
        return Err("model part certificates require a glTF hierarchy".into());
    }
    for part in &context.parts {
        let Some(node) = base.nodes.get(part.node as usize) else {
            return Err(format!("model recipe part {} is out of range", part.node));
        };
        let Some(mesh) = &node.mesh else {
            return Err(format!("model recipe part {} has no mesh", part.node));
        };
        let certificate = provider.read(&part.certificate_source.observation_id(), SOURCE_BYTES)?;
        let artifact = voxy_render::decode_lod_archive(&certificate, LOD_ARCHIVE_LIMITS)
            .map_err(|error| format!("model recipe part {} certificate: {error:?}", part.node))?;
        SceneRenderer::certified_lod_mesh_allocation_bytes(mesh, &artifact)
            .map_err(|error| format!("model recipe part {} base identity: {error:?}", part.node))?;
        part_lods.insert(part.node, Arc::new(artifact));
        if let Some(texture_source) = &part.texture_source {
            part_textures.insert(
                part.node,
                read_recipe_texture(provider, texture_source, context.sidecar.as_ref())?,
            );
        }
    }
    let (texture, multi_material) = if let Some(texture_source) = &context.texture_source {
        (
            Some(read_recipe_texture(
                provider,
                texture_source,
                context.sidecar.as_ref(),
            )?),
            false,
        )
    } else if base.from_gltf {
        match static_texture_binding(&base.nodes) {
            StaticTextureBinding::Single(binding) => {
                let image =
                    base.images.get(binding.image).cloned().ok_or_else(|| {
                        format!("model texture image {} is missing", binding.image)
                    })?;
                (
                    Some(LoadedLodTexture {
                        image,
                        sampling: binding.sampling,
                        use_mips: binding.use_mips,
                    }),
                    false,
                )
            }
            StaticTextureBinding::Multiple => (None, true),
            StaticTextureBinding::None => (None, false),
        }
    } else {
        (None, false)
    };
    Ok(StaticLodAsset {
        mesh: base.mesh,
        artifact: Arc::new(artifact),
        nodes: base.nodes,
        images: base.images,
        from_gltf: base.from_gltf,
        texture,
        part_lods,
        part_textures,
        multi_material,
        sidecar: context.sidecar.map(Box::new),
    })
}

fn finish_skinned_asset(
    provider: &impl ReadSource,
    context: RecipeContext,
    mut model: ModelAsset,
    images: Vec<ImageAsset>,
) -> Result<SkinnedLodAsset, String> {
    if !context.parts.is_empty() {
        return Err("model part certificates require a static glTF base".into());
    }
    if context.texture_source.is_some() {
        return Err("model texture binding requires a static base".into());
    }
    let certificate = provider.read(&context.certificate_source.observation_id(), SOURCE_BYTES)?;
    if model.primitives.len() != 1 {
        return Err("skeletal LOD requires one primitive".into());
    }
    let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
        return Err("animated LOD requires a skinned primitive".into());
    };
    let source = if model.has_morph() {
        let names = model
            .morph_target_names(0)
            .map_err(|error| format!("morph LOD schema: {error}"))?;
        let morph = model
            .morph_source(0)
            .map_err(|error| format!("morph LOD source: {error}"))?
            .ok_or("morph LOD requires a morph source")?;
        voxy_render::decode_skinned_morph_lod_archive(
            Arc::new(mesh.clone()),
            Arc::new(morph),
            &names,
            &certificate,
            LOD_MORPH_ARCHIVE_LIMITS,
        )
        .map_err(|error| format!("skeletal LOD verification: {error}"))?
    } else {
        voxy_render::decode_skinned_lod_archive(
            Arc::new(mesh.clone()),
            &certificate,
            LOD_ARCHIVE_LIMITS,
        )
        .map_err(|error| format!("skeletal LOD verification: {error}"))?
    };
    let palette = model
        .skin_matrices(&model.skeleton.bind_pose())
        .map_err(|error| format!("skeletal LOD palette: {error}"))?;
    if model.has_morph() {
        let frame = model
            .bind_frame()
            .map_err(|error| format!("skeletal LOD palette: {error}"))?;
        let weights = model
            .frame_weights(&frame)
            .map_err(|error| format!("skeletal LOD palette: {error}"))?;
        let bind_weights = weights.first().map_or(&[][..], Vec::as_slice);
        if let Err(error) = source.prepare_morph(&palette, Mat4::IDENTITY, bind_weights) {
            if !matches!(error, voxy_render::SkinnedLodError::MorphWeightOutOfBounds) {
                return Err(format!("skeletal LOD palette: {error}"));
            }
            // Authored defaults outside the certified bound force LOD0 at
            // runtime; still validate the morph/skin path at the weight origin.
            let zeros = vec![0.0_f32; bind_weights.len()];
            source
                .prepare_morph(&palette, Mat4::IDENTITY, &zeros)
                .map_err(|error| format!("skeletal LOD palette: {error}"))?;
        }
    } else {
        source
            .prepare(&palette, Mat4::IDENTITY)
            .map_err(|error| format!("skeletal LOD palette: {error}"))?;
    }
    if let Some(cfg) = context.sidecar {
        apply_texture_sidecar(&mut model, cfg);
    }
    Ok(SkinnedLodAsset {
        model: Arc::new(model),
        lod: Arc::new(source),
        images,
    })
}

/// Load and verify a static `.vmodel` recipe from any bounded project provider.
///
/// # Errors
/// Rejects malformed/oversized recipes, unsupported versions, missing or
/// animated bases, invalid certificates and base-position mismatches.
#[cfg(test)]
pub(crate) fn load_static_lod_model(
    provider: &impl ReadSource,
    source: &SourcePath,
) -> Result<StaticLodAsset, String> {
    let context = load_recipe_context(provider, source)?;
    match load_base(provider, &context.base_source)? {
        LoadedBase::Static(base) => finish_static_asset(provider, context, base),
        LoadedBase::Animated { .. } => {
            Err("certified LOD model base must be static geometry".into())
        }
    }
}

/// Load and verify a `.vmodel` recipe, accepting static and skinned bases.
///
/// # Errors
/// Rejects malformed/oversized recipes, unsupported versions, missing or
/// unsupported bases, invalid certificates, palette failures and source mismatches.
pub(crate) fn load_lod_model(
    provider: &impl ReadSource,
    source: &SourcePath,
) -> Result<LoadedLodModel, String> {
    let context = load_recipe_context(provider, source)?;
    match load_base(provider, &context.base_source)? {
        LoadedBase::Static(base) => finish_static_asset(provider, context, base)
            .map(|asset| LoadedLodModel::Static(Box::new(asset))),
        LoadedBase::Animated { model, images } => {
            finish_skinned_asset(provider, context, model, images).map(LoadedLodModel::Skinned)
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    pub(crate) const SQUARE_OBJ: &str = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3\nf 1 3 4\n";
    pub(crate) const SQUARE_POSITIONS: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    pub(crate) const SQUARE_BASE_INDICES: [u32; 6] = [0, 1, 2, 0, 2, 3];
    pub(crate) const SQUARE_COARSE_INDICES: [u32; 3] = [0, 1, 2];

    /// Encodes a verified two-level archive: the full square and one triangle.
    pub(crate) fn encode_two_level_archive(
        positions: &[[f32; 3]],
        base: &[u32],
        coarse: &[u32],
    ) -> Vec<u8> {
        let source = voxy_render::LodSurface {
            positions,
            indices: base,
        };
        let approximation = voxy_render::LodSurface {
            positions,
            indices: coarse,
        };
        let witnesses =
            voxy_render::generate_subdivided_lod_witnesses(source, approximation, 0, 100).unwrap();
        voxy_render::encode_lod_archive(
            positions,
            base,
            &[voxy_render::CertifiedLodSubdivisionVariant {
                indices: coarse.to_vec(),
                source_to_variant: witnesses.source_to_approximation,
                variant_to_source: witnesses.approximation_to_source,
            }],
            voxy_render::LodArchiveLimits {
                bytes: 4096,
                positions: positions.len(),
                levels: 2,
                indices: base.len() + coarse.len(),
                cells: base.len() / 3 + coarse.len() / 3,
            },
        )
        .unwrap()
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

    /// A minimal skinned GLB: square mesh on one joint, two-level witnessable.
    pub(crate) fn skinned_glb() -> Vec<u8> {
        let mut bin = Vec::new();
        for point in SQUARE_POSITIONS {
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
        for index in SQUARE_BASE_INDICES {
            bin.extend_from_slice(&(index as u16).to_le_bytes());
        }
        for value in [0.0_f32, 1.0] {
            bin.extend_from_slice(&value.to_le_bytes());
        }
        for point in [[0.0_f32, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for value in point {
                bin.extend_from_slice(&value.to_le_bytes());
            }
        }
        let document = serde_json::json!({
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
        encode_glb(&document, &bin)
    }

    fn skinned_glb_with(mut edit: impl FnMut(&mut serde_json::Value)) -> Vec<u8> {
        let glb = skinned_glb();
        let json_len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let mut document: serde_json::Value =
            serde_json::from_slice(&glb[20..20 + json_len]).unwrap();
        let bin_len =
            u32::from_le_bytes(glb[20 + json_len..24 + json_len].try_into().unwrap()) as usize;
        let bin = &glb[28 + json_len..28 + json_len + bin_len];
        edit(&mut document);
        encode_glb(&document, bin)
    }

    /// Skinned morph fixture with an authored default weight and target deltas
    /// equal to the base positions (accessor 0 reused as the morph target).
    pub(crate) fn skinned_glb_with_morph_weight(weight: f32) -> Vec<u8> {
        skinned_glb_with(|document| {
            document["meshes"][0]["primitives"][0]["targets"] =
                serde_json::json!([{"POSITION": 0}]);
            document["meshes"][0]["weights"] = serde_json::json!([weight]);
            document["nodes"][1]["weights"] = serde_json::json!([weight]);
        })
    }

    /// Encodes a verified two-level morph archive for a skinned morph GLB.
    pub(crate) fn skinned_morph_archive_for(glb: &[u8], bound: f32) -> Vec<u8> {
        let model = ModelAsset::parse_animated(glb, &[], SKIN_MODEL_LIMITS).unwrap();
        let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
            panic!("skinned fixture required");
        };
        let morph = model.morph_source(0).unwrap().unwrap();
        let names = model.morph_target_names(0).unwrap();
        let positions: Vec<_> = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.position)
            .collect();
        let source = voxy_render::LodSurface {
            positions: &positions,
            indices: mesh.indices(),
        };
        let approximation = voxy_render::LodSurface {
            positions: &positions,
            indices: &SQUARE_COARSE_INDICES,
        };
        let proof =
            voxy_render::generate_subdivided_lod_witnesses(source, approximation, 0, 100).unwrap();
        voxy_render::encode_skinned_morph_lod_archive(
            mesh,
            &morph,
            &names,
            &vec![bound; names.len()],
            &[voxy_render::CertifiedLodSubdivisionVariant {
                indices: SQUARE_COARSE_INDICES.to_vec(),
                source_to_variant: proof.source_to_approximation,
                variant_to_source: proof.approximation_to_source,
            }],
            LOD_MORPH_ARCHIVE_LIMITS,
        )
        .unwrap()
    }

    /// Model and decoded morph LOD source for runtime tests.
    pub(crate) fn morph_skinned_fixture(
        glb: &[u8],
        bound: f32,
    ) -> (Arc<ModelAsset>, Arc<SkinnedLodMesh>) {
        let model = Arc::new(ModelAsset::parse_animated(glb, &[], SKIN_MODEL_LIMITS).unwrap());
        let archive = skinned_morph_archive_for(glb, bound);
        let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
            panic!("skinned fixture required");
        };
        let morph = model.morph_source(0).unwrap().unwrap();
        let names = model.morph_target_names(0).unwrap();
        let lod = voxy_render::decode_skinned_morph_lod_archive(
            Arc::new(mesh.clone()),
            Arc::new(morph),
            &names,
            &archive,
            LOD_MORPH_ARCHIVE_LIMITS,
        )
        .unwrap();
        (model, Arc::new(lod))
    }

    pub(crate) fn skinned_glb_with_two_primitives() -> Vec<u8> {
        skinned_glb_with(|document| {
            let primitive = document["meshes"][0]["primitives"][0].clone();
            document["meshes"][0]["primitives"] = serde_json::json!([primitive.clone(), primitive]);
        })
    }

    fn skinned_model_and_archive() -> (Arc<ModelAsset>, Vec<u8>) {
        let glb = skinned_glb();
        let model = Arc::new(ModelAsset::parse_animated(&glb, &[], SKIN_MODEL_LIMITS).unwrap());
        let archive = {
            let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
                panic!("skinned fixture required");
            };
            let positions: Vec<_> = mesh
                .vertices()
                .iter()
                .map(|vertex| vertex.position)
                .collect();
            encode_two_level_archive(&positions, mesh.indices(), &SQUARE_COARSE_INDICES)
        };
        (model, archive)
    }

    pub(crate) fn skinned_archive() -> Vec<u8> {
        skinned_model_and_archive().1
    }

    pub(crate) fn skinned_fixture() -> (Arc<ModelAsset>, Arc<SkinnedLodMesh>) {
        let (model, archive) = skinned_model_and_archive();
        let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
            panic!("skinned fixture required");
        };
        let lod = voxy_render::decode_skinned_lod_archive(
            Arc::new(mesh.clone()),
            &archive,
            LOD_ARCHIVE_LIMITS,
        )
        .unwrap();
        (model, Arc::new(lod))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use voxy_assets::{AssetSourceProvider, FileInputs, PROJECT_PACKAGE_LIMITS, ResourcePackage};
    use voxy_model::NormalImportMode;

    const SIZE: f32 = 2.0;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "voxy-player-lod-{name}-{}-{unique}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn provider(root: &Path) -> AssetSourceProvider {
        AssetSourceProvider::from_files(FileInputs::new(root).unwrap())
    }

    fn write_obj_and_archive(root: &Path, scale: f32) {
        let positions: Vec<[f32; 3]> = test_support::SQUARE_POSITIONS
            .iter()
            .map(|point| [point[0] * scale, point[1] * scale, point[2] * scale])
            .collect();
        let archive = test_support::encode_two_level_archive(
            &positions,
            &test_support::SQUARE_BASE_INDICES,
            &test_support::SQUARE_COARSE_INDICES,
        );
        std::fs::write(root.join("base.obj"), test_support::SQUARE_OBJ).unwrap();
        std::fs::write(root.join("proof.lod"), archive).unwrap();
    }

    fn write_recipe(root: &Path, base: &str, certificate: &str) {
        std::fs::write(
            root.join("mesh.vmodel"),
            serde_json::json!({
                "version": 1,
                "base": base,
                "certificate": certificate,
            })
            .to_string(),
        )
        .unwrap();
    }

    fn load(root: &Path) -> Result<StaticLodAsset, String> {
        load_static_lod_model(&provider(root), &SourcePath::new("mesh.vmodel").unwrap())
    }

    fn load_any(root: &Path) -> Result<LoadedLodModel, String> {
        load_lod_model(&provider(root), &SourcePath::new("mesh.vmodel").unwrap())
    }

    fn write_skinned_recipe(root: &Path) {
        std::fs::write(root.join("base.glb"), test_support::skinned_glb()).unwrap();
        std::fs::write(root.join("proof.lod"), test_support::skinned_archive()).unwrap();
        write_recipe(root, "base.glb", "proof.lod");
    }

    fn gltf_json(uri: Option<&str>) -> Vec<u8> {
        let buffer = uri.map_or_else(
            || serde_json::json!({"byteLength": 60}),
            |uri| serde_json::json!({"uri": uri, "byteLength": 60}),
        );
        serde_json::to_vec(&serde_json::json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"mesh": 0}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "accessors": [
                {
                    "bufferView": 0,
                    "componentType": 5126,
                    "count": 4,
                    "type": "VEC3",
                    "min": [0.0, 0.0, 0.0],
                    "max": [1.0, 1.0, 0.0]
                },
                {
                    "bufferView": 1,
                    "componentType": 5123,
                    "count": 6,
                    "type": "SCALAR"
                }
            ],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 48, "target": 34962},
                {"buffer": 0, "byteOffset": 48, "byteLength": 12, "target": 34963}
            ],
            "buffers": [buffer]
        }))
        .unwrap()
    }

    fn gltf_buffer() -> Vec<u8> {
        let mut bytes = Vec::with_capacity(60);
        for point in test_support::SQUARE_POSITIONS {
            for value in point {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        for index in test_support::SQUARE_BASE_INDICES {
            bytes.extend_from_slice(&(index as u16).to_le_bytes());
        }
        bytes
    }

    fn glb_bytes() -> Vec<u8> {
        let json = gltf_json(None);
        let bin = gltf_buffer();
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
        glb.extend_from_slice(&bin);
        glb.resize(glb.len() + bin_padded - bin.len(), 0);
        glb
    }

    #[test]
    fn valid_obj_recipe_loads_certificate_and_applies_base_sidecar_before_identity() {
        let dir = TempDir::new("obj");
        write_obj_and_archive(&dir.0, 1.0);
        write_recipe(&dir.0, "base.obj", "proof.lod");
        let asset = load(&dir.0).unwrap();
        assert_eq!(asset.artifact.indices().levels().len(), 2);
        assert_eq!(asset.mesh.vertices().len(), 4);
        assert_eq!(asset.mesh.indices(), test_support::SQUARE_BASE_INDICES);
        assert!(!asset.from_gltf);

        let sidecar = serde_json::to_vec(&ModelImportConfig {
            uniform_scale: SIZE,
            ..ModelImportConfig::default()
        })
        .unwrap();
        std::fs::write(dir.0.join("base.obj.import.json"), sidecar).unwrap();
        // The certificate must certify the transformed base once the base sidecar applies.
        assert!(load(&dir.0).unwrap_err().contains("LOD base identity"));
        write_obj_and_archive(&dir.0, SIZE);
        let asset = load(&dir.0).unwrap();
        assert_eq!(asset.mesh.vertices()[1].position, [SIZE, 0.0, 0.0]);
    }

    #[test]
    fn valid_gltf_and_glb_bases_load_certified_positions() {
        let dir = TempDir::new("gltf");
        let archive = test_support::encode_two_level_archive(
            &test_support::SQUARE_POSITIONS,
            &test_support::SQUARE_BASE_INDICES,
            &test_support::SQUARE_COARSE_INDICES,
        );
        std::fs::write(dir.0.join("proof.lod"), &archive).unwrap();
        std::fs::write(dir.0.join("base.bin"), gltf_buffer()).unwrap();
        std::fs::write(dir.0.join("base.gltf"), gltf_json(Some("base.bin"))).unwrap();
        write_recipe(&dir.0, "base.gltf", "proof.lod");
        let gltf = load(&dir.0).unwrap();
        assert!(gltf.from_gltf);
        assert_eq!(gltf.mesh.vertices().len(), 4);
        assert_eq!(gltf.nodes.len(), 1);
        assert_eq!(gltf.mesh.indices(), test_support::SQUARE_BASE_INDICES);

        std::fs::write(dir.0.join("base.glb"), glb_bytes()).unwrap();
        write_recipe(&dir.0, "base.glb", "proof.lod");
        let glb = load(&dir.0).unwrap();
        assert!(glb.from_gltf);
        assert_eq!(glb.mesh.vertices().len(), 4);
        assert_eq!(glb.mesh.indices(), test_support::SQUARE_BASE_INDICES);
    }

    #[test]
    fn valid_skinned_glb_recipe_loads_animated_model_and_certified_levels() {
        let dir = TempDir::new("skinned");
        write_skinned_recipe(&dir.0);
        let LoadedLodModel::Skinned(asset) = load_any(&dir.0).unwrap() else {
            panic!("skinned recipe resolved to a static asset");
        };
        assert_eq!(asset.model.primitives.len(), 1);
        assert!(!asset.model.animations.is_empty());
        assert_eq!(
            asset.lod.indices(0),
            Some(test_support::SQUARE_BASE_INDICES.as_slice())
        );
        assert_eq!(
            asset.lod.indices(1),
            Some(test_support::SQUARE_COARSE_INDICES.as_slice())
        );
        assert_eq!(asset.lod.indices(2), None);
        let palette = asset
            .model
            .skin_matrices(&asset.model.skeleton.bind_pose())
            .unwrap();
        let prepared = asset.lod.prepare(&palette, Mat4::IDENTITY).unwrap();
        assert_eq!(prepared.levels().len(), 2);
        assert_eq!(asset.lod.mesh().vertices().len(), 4);
        assert!(asset.images.is_empty());
    }

    #[test]
    fn skinned_recipe_rejects_corrupt_certificates_and_source_mismatches() {
        let dir = TempDir::new("skinned-reject");
        write_skinned_recipe(&dir.0);
        std::fs::write(dir.0.join("proof.lod"), b"changed").unwrap();
        assert!(
            load_any(&dir.0)
                .unwrap_err()
                .contains("skeletal LOD verification")
        );

        // A structurally valid archive whose base indices differ from the skinned mesh.
        let alternate = test_support::encode_two_level_archive(
            &test_support::SQUARE_POSITIONS,
            &[0, 2, 1, 0, 1, 3],
            &[0, 2, 1],
        );
        std::fs::write(dir.0.join("proof.lod"), alternate).unwrap();
        let error = load_any(&dir.0).unwrap_err();
        assert!(error.contains("skeletal LOD verification"), "{error}");
    }

    #[test]
    fn morph_recipe_accepts_matching_certificate_and_rejects_mismatches() {
        let dir = TempDir::new("morph");
        let glb = test_support::skinned_glb_with_morph_weight(0.5);
        let archive = test_support::skinned_morph_archive_for(&glb, 1.0);
        std::fs::write(dir.0.join("base.glb"), &glb).unwrap();
        std::fs::write(dir.0.join("proof.lod"), &archive).unwrap();
        write_recipe(&dir.0, "base.glb", "proof.lod");
        let LoadedLodModel::Skinned(asset) = load_any(&dir.0).unwrap() else {
            panic!("morph recipe resolved to a static asset");
        };
        assert!(asset.model.has_morph());
        assert_eq!(asset.lod.morph_weight_bounds(), Some(&[1.0_f32][..]));
        assert_eq!(
            asset.lod.morph_targets().unwrap()[0].name.as_ref(),
            "node1.weight0"
        );
        let palette = asset
            .model
            .skin_matrices(&asset.model.skeleton.bind_pose())
            .unwrap();
        let prepared = asset
            .lod
            .prepare_morph(&palette, Mat4::IDENTITY, &[0.5])
            .unwrap();
        assert_eq!(prepared.weights(), &[0.5]);
        // Base vertex 3 has target delta equal to its position, so 0.5 weight
        // doubles that corner locally.
        assert_eq!(prepared.positions()[3], [0.0, 1.5, 0.0]);

        // A bound tighter than the authored default still loads; runtime must
        // then fall back to base geometry instead of an uncertified level.
        let tight = test_support::skinned_morph_archive_for(&glb, 0.25);
        std::fs::write(dir.0.join("proof.lod"), &tight).unwrap();
        assert!(matches!(
            load_any(&dir.0).unwrap(),
            LoadedLodModel::Skinned(_)
        ));

        // A legacy static archive cannot certify a morph base.
        std::fs::write(dir.0.join("proof.lod"), test_support::skinned_archive()).unwrap();
        let error = load_any(&dir.0).unwrap_err();
        assert!(error.contains("skeletal LOD verification"), "{error}");

        // Tampered delta bytes differ from the model morph basis.
        let mut tampered = archive.clone();
        let delta = 1.0_f32.to_bits().to_le_bytes();
        let offset = tampered
            .windows(4)
            .rposition(|window| window == delta)
            .unwrap();
        tampered[offset..offset + 4].copy_from_slice(&2.0_f32.to_bits().to_le_bytes());
        std::fs::write(dir.0.join("proof.lod"), &tampered).unwrap();
        let error = load_any(&dir.0).unwrap_err();
        assert!(error.contains("skeletal LOD verification"), "{error}");
    }

    #[test]
    fn skinned_recipe_rejects_multi_primitive_bases() {
        let dir = TempDir::new("skinned-unsupported");
        std::fs::write(dir.0.join("proof.lod"), test_support::skinned_archive()).unwrap();
        write_recipe(&dir.0, "base.glb", "proof.lod");
        std::fs::write(
            dir.0.join("base.glb"),
            test_support::skinned_glb_with_two_primitives(),
        )
        .unwrap();
        let error = load_any(&dir.0).unwrap_err();
        assert!(error.contains("one primitive"), "{error}");
    }

    #[test]
    fn skinned_recipe_validates_base_and_recipe_sidecars() {
        let dir = TempDir::new("skinned-sidecar");
        write_skinned_recipe(&dir.0);
        let invalid = ModelImportConfig {
            texture_anisotropy: 4,
            texture_mips: false,
            ..ModelImportConfig::default()
        };
        std::fs::write(
            dir.0.join("base.glb.import.json"),
            serde_json::to_vec(&invalid).unwrap(),
        )
        .unwrap();
        assert!(load_any(&dir.0).unwrap_err().contains("anisotropy"));
        std::fs::write(
            dir.0.join("base.glb.import.json"),
            serde_json::to_vec(&ModelImportConfig {
                texture_anisotropy: 8,
                ..ModelImportConfig::default()
            })
            .unwrap(),
        )
        .unwrap();
        assert!(matches!(
            load_any(&dir.0).unwrap(),
            LoadedLodModel::Skinned(_)
        ));
        std::fs::write(
            dir.0.join("mesh.vmodel.import.json"),
            serde_json::to_vec(&invalid).unwrap(),
        )
        .unwrap();
        assert!(load_any(&dir.0).unwrap_err().contains("anisotropy"));
    }

    #[test]
    fn static_loader_still_rejects_animated_gltf_bases() {
        let dir = TempDir::new("static-only");
        write_obj_and_archive(&dir.0, 1.0);
        std::fs::write(dir.0.join("base.glb"), test_support::skinned_glb()).unwrap();
        write_recipe(&dir.0, "base.glb", "proof.lod");
        assert!(load(&dir.0).unwrap_err().contains("static geometry"));
        assert!(matches!(
            load_any(&dir.0).unwrap(),
            LoadedLodModel::Skinned(_)
        ));
    }

    #[test]
    fn malformed_oversized_and_unsupported_recipes_are_rejected() {
        let dir = TempDir::new("recipe");
        write_obj_and_archive(&dir.0, 1.0);
        let cases: [(&str, &str); 5] = [
            ("", "model recipe"),
            ("{", "model recipe"),
            (
                r#"{"version":1,"base":"base.obj","certificate":"proof.lod","extra":1}"#,
                "model recipe",
            ),
            (
                r#"{"version":2,"base":"base.obj","certificate":"proof.lod"}"#,
                "unsupported model recipe version",
            ),
            (r#"{"version":1,"base":"base.obj"}"#, "model recipe"),
        ];
        for (recipe, expected) in cases {
            std::fs::write(dir.0.join("mesh.vmodel"), recipe).unwrap();
            let error = load(&dir.0).unwrap_err();
            assert!(error.contains(expected), "{recipe}: {error}");
        }
        let mut oversized =
            br#"{"version":1,"base":"base.obj","certificate":"proof.lod"}"#.to_vec();
        oversized.resize(MAX_RECIPE_BYTES + 1, b' ');
        std::fs::write(dir.0.join("mesh.vmodel"), oversized).unwrap();
        assert!(load(&dir.0).unwrap_err().contains("recipe byte budget"));
    }

    #[test]
    fn missing_invalid_and_mismatched_dependencies_are_rejected() {
        let dir = TempDir::new("reject");
        write_obj_and_archive(&dir.0, 1.0);
        write_recipe(&dir.0, "base.obj", "proof.lod");
        assert!(load(&dir.0).is_ok());

        write_recipe(&dir.0, "missing.obj", "proof.lod");
        assert!(load(&dir.0).unwrap_err().contains("missing.obj"));
        write_recipe(&dir.0, "../escape.obj", "proof.lod");
        assert!(load(&dir.0).unwrap_err().contains("model recipe base"));
        write_recipe(&dir.0, "base.txt", "proof.lod");
        std::fs::write(dir.0.join("base.txt"), b"v 0 0 0\n").unwrap();
        assert!(load(&dir.0).unwrap_err().contains("OBJ, glTF or GLB"));
        std::fs::write(dir.0.join("base.gltf"), b"not gltf").unwrap();
        write_recipe(&dir.0, "base.gltf", "proof.lod");
        assert!(load(&dir.0).unwrap_err().contains("LOD base glTF"));
        write_recipe(&dir.0, "base.obj", "missing.lod");
        assert!(load(&dir.0).unwrap_err().contains("missing.lod"));
        std::fs::write(dir.0.join("proof.lod"), b"changed").unwrap();
        write_recipe(&dir.0, "base.obj", "proof.lod");
        assert!(
            load(&dir.0)
                .unwrap_err()
                .contains("LOD certificate verification")
        );
        write_obj_and_archive(&dir.0, 1.0);
        std::fs::write(
            dir.0.join("base.obj"),
            "v 2 0 0\nv 0 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3\nf 1 3 4\n",
        )
        .unwrap();
        assert!(load(&dir.0).unwrap_err().contains("LOD base identity"));

        let fox = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/fox/Fox.glb");
        std::fs::copy(fox, dir.0.join("animated.glb")).unwrap();
        write_recipe(&dir.0, "animated.glb", "proof.lod");
        assert!(load(&dir.0).unwrap_err().contains("static geometry"));
    }

    #[test]
    fn base_sidecar_calculate_normals_is_applied_to_certified_mesh() {
        let dir = TempDir::new("normals");
        write_obj_and_archive(&dir.0, 1.0);
        write_recipe(&dir.0, "base.obj", "proof.lod");
        let cfg = ModelImportConfig {
            normals: NormalImportMode::Calculate,
            ..ModelImportConfig::default()
        };
        std::fs::write(
            dir.0.join("base.obj.import.json"),
            serde_json::to_vec(&cfg).unwrap(),
        )
        .unwrap();
        let asset = load(&dir.0).unwrap();
        assert!(asset.mesh.authored_normals().is_some());
        assert_eq!(asset.mesh.indices(), test_support::SQUARE_BASE_INDICES);
    }

    #[test]
    fn gltf_base_sidecar_transforms_combined_mesh_and_nodes_before_identity() {
        let dir = TempDir::new("gltf-sidecar");
        let scaled: Vec<[f32; 3]> = test_support::SQUARE_POSITIONS
            .iter()
            .map(|point| [point[0] * SIZE, point[1] * SIZE, point[2] * SIZE])
            .collect();
        let archive = test_support::encode_two_level_archive(
            &scaled,
            &test_support::SQUARE_BASE_INDICES,
            &test_support::SQUARE_COARSE_INDICES,
        );
        std::fs::write(dir.0.join("proof.lod"), &archive).unwrap();
        std::fs::write(dir.0.join("base.bin"), gltf_buffer()).unwrap();
        std::fs::write(dir.0.join("base.gltf"), gltf_json(Some("base.bin"))).unwrap();
        write_recipe(&dir.0, "base.gltf", "proof.lod");
        std::fs::write(
            dir.0.join("base.gltf.import.json"),
            serde_json::to_vec(&ModelImportConfig {
                uniform_scale: SIZE,
                ..ModelImportConfig::default()
            })
            .unwrap(),
        )
        .unwrap();
        let asset = load(&dir.0).unwrap();
        assert_eq!(asset.mesh.vertices()[1].position, [SIZE, 0.0, 0.0]);
        let node = asset.nodes[0].mesh.as_ref().unwrap();
        assert_eq!(node.vertices()[1].position, [SIZE, 0.0, 0.0]);
    }

    #[test]
    fn recipe_source_sidecar_is_validated_and_retained_for_gltf_parts() {
        let dir = TempDir::new("recipe-sidecar");
        write_obj_and_archive(&dir.0, 1.0);
        write_recipe(&dir.0, "base.obj", "proof.lod");
        let invalid = ModelImportConfig {
            texture_anisotropy: 4,
            texture_mips: false,
            ..ModelImportConfig::default()
        };
        std::fs::write(
            dir.0.join("mesh.vmodel.import.json"),
            serde_json::to_vec(&invalid).unwrap(),
        )
        .unwrap();
        assert!(
            load(&dir.0)
                .unwrap_err()
                .contains("model import anisotropy")
        );
        let valid = ModelImportConfig {
            texture_anisotropy: 8,
            ..ModelImportConfig::default()
        };
        std::fs::write(
            dir.0.join("mesh.vmodel.import.json"),
            serde_json::to_vec(&valid).unwrap(),
        )
        .unwrap();
        let asset = load(&dir.0).unwrap();
        assert_eq!(asset.sidecar.as_deref(), Some(&valid));
        assert_eq!(asset.mesh.vertices()[1].position, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn packaged_provider_resolves_vmodel_base_and_certificate() {
        let dir = TempDir::new("package");
        std::fs::create_dir_all(dir.0.join("models")).unwrap();
        write_obj_and_archive(&dir.0.join("models"), 1.0);
        write_recipe(&dir.0.join("models"), "base.obj", "proof.lod");
        let files: Vec<_> = ["models/mesh.vmodel", "models/base.obj", "models/proof.lod"]
            .into_iter()
            .map(|path| {
                (
                    SourcePath::new(path).unwrap(),
                    std::fs::read(dir.0.join(path)).unwrap(),
                )
            })
            .collect();
        let paths: Vec<_> = files.iter().map(|(path, _)| path.clone()).collect();
        let package = ResourcePackage::capture(&paths, PROJECT_PACKAGE_LIMITS, |id, _| {
            files
                .iter()
                .find(|(path, _)| path.observation_id() == *id)
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| format!("missing {}", id.0))
        })
        .unwrap();
        let archive = package.value().to_bytes(PROJECT_PACKAGE_LIMITS).unwrap();
        let provider = AssetSourceProvider::from_package(
            ResourcePackage::from_bytes(&archive, PROJECT_PACKAGE_LIMITS)
                .unwrap()
                .into(),
        );
        let asset =
            load_static_lod_model(&provider, &SourcePath::new("models/mesh.vmodel").unwrap())
                .unwrap();
        assert_eq!(asset.artifact.indices().levels().len(), 2);

        let incomplete: Vec<_> = paths
            .iter()
            .filter(|path| path.as_str() != "models/proof.lod")
            .cloned()
            .collect();
        let package = ResourcePackage::capture(&incomplete, PROJECT_PACKAGE_LIMITS, |id, _| {
            files
                .iter()
                .find(|(path, _)| path.observation_id() == *id)
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| format!("missing {}", id.0))
        })
        .unwrap();
        let archive = package.value().to_bytes(PROJECT_PACKAGE_LIMITS).unwrap();
        let provider = AssetSourceProvider::from_package(
            ResourcePackage::from_bytes(&archive, PROJECT_PACKAGE_LIMITS)
                .unwrap()
                .into(),
        );
        assert!(
            load_static_lod_model(&provider, &SourcePath::new("models/mesh.vmodel").unwrap())
                .unwrap_err()
                .contains("missing packaged source")
        );
    }

    fn project_scene() -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "objects": [{
                "id": "mesh-object",
                "parent": null,
                "name": "Mesh",
                "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {"editor.model.v1": "mesh"}
            }]
        }))
        .unwrap()
    }

    fn write_project_files(root: &Path) {
        write_obj_and_archive(root, 1.0);
        write_recipe(root, "base.obj", "proof.lod");
        write_project_metadata(root);
    }

    fn write_skinned_project_files(root: &Path) {
        write_skinned_recipe(root);
        write_project_metadata(root);
    }

    fn write_project_metadata(root: &Path) {
        std::fs::write(
            root.join("assets.json"),
            br#"{"version":1,"assets":[{"asset":"mesh","source":"mesh.vmodel"}]}"#,
        )
        .unwrap();
        std::fs::write(root.join("main.scene.json"), project_scene()).unwrap();
        std::fs::write(
            root.join("project.voxy"),
            br#"{"version":1,"name":"LodPlayer","asset_manifest":"assets.json","startup_scene":"main.scene.json"}"#,
        )
        .unwrap();
    }

    #[test]
    fn runtime_loads_vmodel_from_directory_and_vpak_projects() {
        let dir = TempDir::new("runtime");
        write_project_files(&dir.0);
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&dir.0, &registry).unwrap();
        let runtime =
            crate::runtime::StandaloneRuntime::start(registry.clone(), project, false).unwrap();
        assert_eq!(
            runtime
                .models
                .static_lod("mesh")
                .unwrap()
                .artifact
                .indices()
                .levels()
                .len(),
            2
        );

        let mut files = vec![(
            voxy_assets::PROJECT_LAUNCH_SOURCE.to_owned(),
            br#"{"version":2,"project":"project.voxy"}"#.to_vec(),
        )];
        for name in [
            "project.voxy",
            "assets.json",
            "main.scene.json",
            "mesh.vmodel",
            "base.obj",
            "proof.lod",
        ] {
            files.push((name.to_owned(), std::fs::read(dir.0.join(name)).unwrap()));
        }
        let paths: Vec<_> = files
            .iter()
            .map(|(name, _)| SourcePath::new(name.clone()).unwrap())
            .collect();
        let limits = voxy_assets::PackageLimits {
            max_entries: 16,
            max_payload_bytes: 1024 * 1024,
            max_document_bytes: 4 * 1024 * 1024,
        };
        let package = ResourcePackage::capture(&paths, limits, |id, _| {
            files
                .iter()
                .find(|(name, _)| *name == id.0)
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| format!("missing {}", id.0))
        })
        .unwrap();
        let archive = package.value().to_bytes(limits).unwrap();
        let project =
            crate::loader::LoadedPlayerProject::from_vpak_bytes(&archive, &registry).unwrap();
        let runtime = crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap();
        assert!(runtime.models.static_lod("mesh").is_some());
    }

    #[test]
    fn runtime_loads_skinned_vmodel_from_directory_and_vpak_projects() {
        let dir = TempDir::new("skinned-runtime");
        write_skinned_project_files(&dir.0);
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&dir.0, &registry).unwrap();
        let runtime =
            crate::runtime::StandaloneRuntime::start(registry.clone(), project, false).unwrap();
        assert!(runtime.models.static_lod("mesh").is_none());
        assert!(runtime.models.get("mesh").unwrap().skinned_lod.is_some());

        let mut files = vec![(
            voxy_assets::PROJECT_LAUNCH_SOURCE.to_owned(),
            br#"{"version":2,"project":"project.voxy"}"#.to_vec(),
        )];
        for name in [
            "project.voxy",
            "assets.json",
            "main.scene.json",
            "mesh.vmodel",
            "base.glb",
            "proof.lod",
        ] {
            files.push((name.to_owned(), std::fs::read(dir.0.join(name)).unwrap()));
        }
        let paths: Vec<_> = files
            .iter()
            .map(|(name, _)| SourcePath::new(name.clone()).unwrap())
            .collect();
        let limits = voxy_assets::PackageLimits {
            max_entries: 16,
            max_payload_bytes: 1024 * 1024,
            max_document_bytes: 4 * 1024 * 1024,
        };
        let package = ResourcePackage::capture(&paths, limits, |id, _| {
            files
                .iter()
                .find(|(name, _)| *name == id.0)
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| format!("missing {}", id.0))
        })
        .unwrap();
        let archive = package.value().to_bytes(limits).unwrap();
        let project =
            crate::loader::LoadedPlayerProject::from_vpak_bytes(&archive, &registry).unwrap();
        let runtime = crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap();
        assert!(runtime.models.get("mesh").unwrap().skinned_lod.is_some());
    }

    #[test]
    fn runtime_rejects_corrupt_certificates_and_skinned_mismatches() {
        let dir = TempDir::new("runtime-reject");
        write_project_files(&dir.0);
        std::fs::write(dir.0.join("proof.lod"), b"changed").unwrap();
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&dir.0, &registry).unwrap();
        let error = crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap_err();
        assert!(error.contains("LOD certificate verification"), "{error}");

        write_skinned_project_files(&dir.0);
        std::fs::write(dir.0.join("proof.lod"), b"changed").unwrap();
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&dir.0, &registry).unwrap();
        let error = crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap_err();
        assert!(error.contains("skeletal LOD verification"), "{error}");

        std::fs::write(
            dir.0.join("proof.lod"),
            test_support::encode_two_level_archive(
                &test_support::SQUARE_POSITIONS,
                &[0, 2, 1, 0, 1, 3],
                &[0, 2, 1],
            ),
        )
        .unwrap();
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&dir.0, &registry).unwrap();
        let error = crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap_err();
        assert!(error.contains("skeletal LOD verification"), "{error}");
    }

    const PARITY_TINT_PNG: &[u8] = include_bytes!("../../../voxy_render/examples/assets/tint.png");

    fn parity_static_gltf() -> (serde_json::Value, Vec<u8>) {
        let mut bytes = Vec::new();
        for value in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend([0u16, 1, 2].iter().flat_map(|index| index.to_le_bytes()));
        bytes.extend([0u8, 0]);
        for value in [0f32, 0., 1., 0., 0., 1.] {
            bytes.extend(value.to_le_bytes());
        }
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
            "buffers": [{"uri": "base.bin", "byteLength": 68}],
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

    fn parity_static_sidecar() -> ModelImportConfig {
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
                voxy_model::MaterialTextureSettings {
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
                voxy_model::MaterialTextureSettings {
                    texture_linear: Some(false),
                    texture_mips: Some(false),
                    texture_wrap: None,
                    texture_anisotropy: None,
                },
            )
            .unwrap();
        cfg
    }

    fn write_parity_static(root: &Path, sidecar: &ModelImportConfig) {
        let (document, bin) = parity_static_gltf();
        std::fs::write(
            root.join("base.gltf"),
            serde_json::to_vec(&document).unwrap(),
        )
        .unwrap();
        std::fs::write(root.join("base.bin"), bin).unwrap();
        std::fs::write(root.join("tint.png"), PARITY_TINT_PNG).unwrap();
        std::fs::write(
            root.join("base.gltf.import.json"),
            serde_json::to_vec(sidecar).unwrap(),
        )
        .unwrap();
    }

    /// Editor Play parity fixture: the same multi-material glTF, sidecar and expected
    /// table as `import::material_override_tests::per_material_overrides_apply_to_static_nodes_and_unlisted_keep_model_wide`.
    #[test]
    fn parity_static_loader_matches_editor_play_per_material_table() {
        let dir = TempDir::new("static-materials");
        let sidecar = parity_static_sidecar();
        write_parity_static(&dir.0, &sidecar);
        let base = load_base(&provider(&dir.0), &SourcePath::new("base.gltf").unwrap()).unwrap();
        let LoadedBase::Static(base) = base else {
            panic!("static base required");
        };
        assert!(base.from_gltf);
        let node = |name: &str| base.nodes.iter().find(|node| node.name == name).unwrap();
        let mirror_linear = voxy_render::TextureSampling {
            wrap_u: voxy_render::TextureWrap::Mirror,
            wrap_v: voxy_render::TextureWrap::Mirror,
            min_filter: voxy_render::TextureFilter::Linear,
            mag_filter: voxy_render::TextureFilter::Linear,
            mipmap_filter: Some(voxy_render::TextureFilter::Linear),
            anisotropy: 4,
        };
        assert_eq!(node("bark").material, "Bark");
        assert_eq!(node("bark").image, Some(0));
        assert_eq!(node("bark").sampling, mirror_linear);
        assert!(node("bark").use_mips);
        let nearest_repeat = voxy_render::TextureSampling {
            wrap_u: voxy_render::TextureWrap::Repeat,
            wrap_v: voxy_render::TextureWrap::Repeat,
            min_filter: voxy_render::TextureFilter::Nearest,
            mag_filter: voxy_render::TextureFilter::Nearest,
            mipmap_filter: Some(voxy_render::TextureFilter::Nearest),
            anisotropy: 1,
        };
        assert_eq!(node("unnamed").material, "material#1");
        assert_eq!(node("unnamed").sampling, nearest_repeat);
        assert!(!node("unnamed").use_mips);
        for name in ["trunk", "plain", "root"] {
            assert_eq!(node(name).sampling, sidecar.sampling(), "{name}");
            assert_eq!(node(name).use_mips, sidecar.texture_mips, "{name}");
        }
        assert_eq!(node("trunk").material, "Trunk");
        assert_eq!(node("plain").material, voxy_model::DEFAULT_MATERIAL_KEY);
        assert_eq!(
            base.nodes
                .iter()
                .filter(|node| node.mesh.is_some())
                .map(|node| node.material.as_str())
                .collect::<std::collections::BTreeSet<_>>(),
            ["Bark", "Trunk", "material#1", "material#default"]
                .into_iter()
                .collect()
        );
        // Invalid per-material overrides still reject before publishing the base.
        let invalid = serde_json::json!({
            "version": 1, "uniform_scale": 1.0, "swap_yz": false, "flip_v": false,
            "texture_linear": true, "texture_mips": true,
            "materials": {"Bark": {"texture_anisotropy": 8, "texture_linear": false}}
        });
        std::fs::write(
            dir.0.join("base.gltf.import.json"),
            serde_json::to_vec(&invalid).unwrap(),
        )
        .unwrap();
        let error = load_base(&provider(&dir.0), &SourcePath::new("base.gltf").unwrap())
            .err()
            .expect("invalid per-material sidecar must reject");
        assert!(error.contains("anisotropy"), "{error}");
    }

    fn textured_square_gltf() -> (serde_json::Value, Vec<u8>) {
        let mut bytes = Vec::new();
        for point in test_support::SQUARE_POSITIONS {
            for value in point {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        for index in test_support::SQUARE_BASE_INDICES {
            bytes.extend_from_slice(&(index as u16).to_le_bytes());
        }
        for uv in [0f32, 0., 1., 0., 1., 1., 0., 1.] {
            bytes.extend_from_slice(&uv.to_le_bytes());
        }
        assert_eq!(bytes.len(), 92);
        let mesh = |material: u8| {
            serde_json::json!({"primitives": [{
                "attributes": {"POSITION": 0, "TEXCOORD_0": 2},
                "indices": 1,
                "material": material
            }]})
        };
        let document = serde_json::json!({
            "asset": {"version": "2.0"},
            "buffers": [{"uri": "base.bin", "byteLength": 92}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 48},
                {"buffer": 0, "byteOffset": 48, "byteLength": 12},
                {"buffer": 0, "byteOffset": 60, "byteLength": 32}
            ],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
                 "min": [0, 0, 0], "max": [1, 1, 0]},
                {"bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR"},
                {"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"}
            ],
            "images": [{"uri": "tint.png"}],
            "samplers": [
                {"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497},
                {"magFilter": 9728, "minFilter": 9728, "wrapS": 33071, "wrapT": 33071}
            ],
            "textures": [
                {"sampler": 0, "source": 0},
                {"sampler": 1, "source": 0}
            ],
            "materials": [
                {"name": "Bark", "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}},
                {"name": "Trunk", "pbrMetallicRoughness": {"baseColorTexture": {"index": 1}}}
            ],
            "meshes": [mesh(0), mesh(1)],
            "nodes": [
                {"name": "root", "children": [1, 2]},
                {"name": "bark", "mesh": 0},
                {"name": "trunk", "mesh": 1}
            ],
            "scenes": [{"nodes": [0]}],
            "scene": 0
        });
        (document, bytes)
    }

    #[test]
    fn static_lod_recipe_retains_per_material_base_and_recipe_sidecars() {
        let dir = TempDir::new("static-lod-materials");
        // Two textured primitives expand to two copies of the square in the
        // combined base mesh, so the certificate certifies those eight positions.
        let positions: Vec<[f32; 3]> = test_support::SQUARE_POSITIONS
            .iter()
            .chain(test_support::SQUARE_POSITIONS.iter())
            .copied()
            .collect();
        let base_indices: Vec<u32> = test_support::SQUARE_BASE_INDICES
            .iter()
            .copied()
            .chain(
                test_support::SQUARE_BASE_INDICES
                    .iter()
                    .map(|index| *index + 4),
            )
            .collect();
        let archive =
            test_support::encode_two_level_archive(&positions, &base_indices, &[0, 1, 2, 4, 5, 6]);
        std::fs::write(dir.0.join("proof.lod"), archive).unwrap();
        let (document, bin) = textured_square_gltf();
        std::fs::write(
            dir.0.join("base.gltf"),
            serde_json::to_vec(&document).unwrap(),
        )
        .unwrap();
        std::fs::write(dir.0.join("base.bin"), bin).unwrap();
        std::fs::write(dir.0.join("tint.png"), PARITY_TINT_PNG).unwrap();
        let mut base_cfg = ModelImportConfig::default();
        base_cfg
            .materials
            .insert(
                "Bark",
                voxy_model::MaterialTextureSettings {
                    texture_linear: Some(true),
                    texture_mips: Some(true),
                    texture_wrap: Some(voxy_render::TextureWrap::Mirror),
                    texture_anisotropy: Some(4),
                },
            )
            .unwrap();
        std::fs::write(
            dir.0.join("base.gltf.import.json"),
            serde_json::to_vec(&base_cfg).unwrap(),
        )
        .unwrap();
        write_recipe(&dir.0, "base.gltf", "proof.lod");
        let asset = load(&dir.0).unwrap();
        assert!(
            asset.multi_material,
            "two base materials use grouped fallback"
        );
        assert!(asset.texture.is_none());
        let node = |name: &str| asset.nodes.iter().find(|node| node.name == name).unwrap();
        assert_eq!(node("bark").material, "Bark");
        assert_eq!(node("bark").sampling, base_cfg.material_sampling("Bark"));
        assert_eq!(node("bark").sampling.anisotropy, 4);
        assert!(node("bark").use_mips);
        assert_eq!(node("trunk").material, "Trunk");
        assert_eq!(node("trunk").sampling, base_cfg.sampling());
        assert!(node("trunk").use_mips);
        // Recipe-source sidecar is validated and retained for selected glTF parts.
        let mut recipe_cfg = ModelImportConfig::default();
        recipe_cfg
            .materials
            .insert(
                "Bark",
                voxy_model::MaterialTextureSettings {
                    texture_wrap: Some(voxy_render::TextureWrap::Repeat),
                    ..Default::default()
                },
            )
            .unwrap();
        std::fs::write(
            dir.0.join("mesh.vmodel.import.json"),
            serde_json::to_vec(&recipe_cfg).unwrap(),
        )
        .unwrap();
        let asset = load(&dir.0).unwrap();
        assert!(asset.multi_material);
        assert_eq!(asset.sidecar.as_deref(), Some(&recipe_cfg));
        assert_eq!(
            asset
                .sidecar
                .as_deref()
                .unwrap()
                .resolve_material("Bark")
                .texture_wrap,
            voxy_render::TextureWrap::Repeat
        );
    }

    #[test]
    fn round27_textured_and_part_lod_fixtures_bind_expected_textures() {
        let docs = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/engine-status-2026-12-12/vmodel");
        let load_from = |project: &str, source: &str| {
            load_static_lod_model(
                &provider(&docs.join(project)),
                &SourcePath::new(source).unwrap(),
            )
        };
        let gltf = load_from("textured/project", "model.vmodel").unwrap();
        assert!(gltf.texture.is_some(), "GLB embedded texture auto-bound");
        assert!(!gltf.multi_material);
        assert_eq!(gltf.images.len(), 1);
        let obj = load_from("textured/project", "obj.vmodel").unwrap();
        assert!(obj.texture.is_some(), "OBJ recipe texture bound");
        assert!(!obj.multi_material);
        assert!(obj.images.is_empty(), "explicit recipe image is separate");
        let parts = load_from("parts-lod/project", "model.vmodel").unwrap();
        assert!(parts.texture.is_none());
        assert!(!parts.multi_material);
        assert_eq!(parts.part_lods.len(), 2);
        assert!(parts.part_lods.contains_key(&1));
        assert!(parts.part_lods.contains_key(&2));
        assert!(parts.part_textures.is_empty());

        // Missing or invalid explicit recipe textures reject during validation.
        let dir = TempDir::new("missing-texture");
        std::fs::copy(
            docs.join("textured/project/base.obj"),
            dir.0.join("base.obj"),
        )
        .unwrap();
        std::fs::copy(
            docs.join("textured/project/obj.lod"),
            dir.0.join("proof.lod"),
        )
        .unwrap();
        for (name, texture) in [("missing", "missing.png"), ("invalid", "bad.png")] {
            if name == "invalid" {
                std::fs::write(dir.0.join(texture), b"not a png").unwrap();
            }
            std::fs::write(
                dir.0.join("mesh.vmodel"),
                serde_json::json!({
                    "version": 1, "base": "base.obj", "certificate": "proof.lod",
                    "texture": texture,
                })
                .to_string(),
            )
            .unwrap();
            let error = load(&dir.0).unwrap_err();
            assert!(error.contains("texture"), "{name}: {error}");
        }
    }

    fn fox_multi_material_gltf() -> (serde_json::Value, Vec<u8>, Vec<u8>) {
        let glb = include_bytes!("../../../voxy_render/examples/assets/fox/Fox.glb");
        let json_len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
        let mut document: serde_json::Value =
            serde_json::from_slice(&glb[20..20 + json_len]).unwrap();
        let bin_start = 20 + json_len + 8;
        let blob = &glb[bin_start..];
        let view_index = document["images"][0]["bufferView"].as_u64().unwrap() as usize;
        let view = &document["bufferViews"][view_index];
        let offset = view["byteOffset"].as_u64().unwrap_or(0) as usize;
        let len = view["byteLength"].as_u64().unwrap() as usize;
        let image = blob[offset..offset + len].to_vec();
        let mut template = document["meshes"][0]["primitives"][0].clone();
        template["material"] = 0.into();
        let mut trunk = template.clone();
        trunk["material"] = 1.into();
        let mut unnamed = template.clone();
        unnamed["material"] = 2.into();
        document["meshes"][0]["primitives"] = serde_json::json!([template, trunk, unnamed]);
        document["materials"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "name": "trunk",
                "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}
            }));
        document["materials"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}
            }));
        document["buffers"][0]["uri"] = "fox.bin".into();
        document["images"][0]
            .as_object_mut()
            .unwrap()
            .remove("bufferView");
        document["images"][0]["uri"] = "fox.png".into();
        (document, blob.to_vec(), image)
    }

    /// Editor Play parity fixture: the same multi-primitive Fox glTF, sidecar and
    /// expected table as `import::animated_tests::animated_per_material_overrides_apply_to_matching_primitives_only`.
    #[test]
    fn parity_animated_loader_matches_editor_play_per_material_table() {
        let dir = TempDir::new("animated-materials");
        let (document, bin, image) = fox_multi_material_gltf();
        std::fs::write(
            dir.0.join("fox.gltf"),
            serde_json::to_vec(&document).unwrap(),
        )
        .unwrap();
        std::fs::write(dir.0.join("fox.bin"), bin).unwrap();
        std::fs::write(dir.0.join("fox.png"), image).unwrap();
        let mut sidecar = ModelImportConfig {
            texture_linear: true,
            texture_mips: false,
            texture_wrap: voxy_render::TextureWrap::Repeat,
            texture_anisotropy: 1,
            ..Default::default()
        };
        sidecar
            .materials
            .insert(
                "fox_material",
                voxy_model::MaterialTextureSettings {
                    texture_linear: Some(true),
                    texture_mips: Some(true),
                    texture_wrap: Some(voxy_render::TextureWrap::Mirror),
                    texture_anisotropy: Some(4),
                },
            )
            .unwrap();
        sidecar
            .materials
            .insert(
                "trunk",
                voxy_model::MaterialTextureSettings {
                    texture_linear: Some(false),
                    texture_mips: Some(false),
                    texture_wrap: Some(voxy_render::TextureWrap::Clamp),
                    texture_anisotropy: Some(1),
                },
            )
            .unwrap();
        sidecar.validate().unwrap();
        std::fs::write(
            dir.0.join("fox.gltf.import.json"),
            serde_json::to_vec(&sidecar).unwrap(),
        )
        .unwrap();
        let base = load_base(&provider(&dir.0), &SourcePath::new("fox.gltf").unwrap()).unwrap();
        let LoadedBase::Animated { model, images } = base else {
            panic!("animated base required");
        };
        assert_eq!(images.len(), 1);
        assert_eq!(model.animations.len(), 3);
        let keys: Vec<_> = model
            .primitives
            .iter()
            .map(|primitive| primitive.material.as_str())
            .collect();
        assert_eq!(keys, ["fox_material", "trunk", "material#2"]);
        let textures: Vec<_> = model
            .primitives
            .iter()
            .map(|primitive| primitive.base_color_texture.unwrap())
            .collect();
        assert_eq!(
            (textures[0].sampling, textures[0].use_mips),
            (
                voxy_render::TextureSampling {
                    wrap_u: voxy_render::TextureWrap::Mirror,
                    wrap_v: voxy_render::TextureWrap::Mirror,
                    min_filter: voxy_render::TextureFilter::Linear,
                    mag_filter: voxy_render::TextureFilter::Linear,
                    mipmap_filter: Some(voxy_render::TextureFilter::Linear),
                    anisotropy: 4,
                },
                true
            )
        );
        assert_eq!(
            (textures[1].sampling, textures[1].use_mips),
            (
                voxy_render::TextureSampling {
                    wrap_u: voxy_render::TextureWrap::Clamp,
                    wrap_v: voxy_render::TextureWrap::Clamp,
                    min_filter: voxy_render::TextureFilter::Nearest,
                    mag_filter: voxy_render::TextureFilter::Nearest,
                    mipmap_filter: Some(voxy_render::TextureFilter::Nearest),
                    anisotropy: 1,
                },
                false
            )
        );
        // Unlisted animated material keeps the model-wide settings.
        assert_eq!(
            (textures[2].sampling, textures[2].use_mips),
            (sidecar.sampling(), sidecar.texture_mips)
        );
    }
}
