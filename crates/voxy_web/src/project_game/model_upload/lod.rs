//! Certified `.vmodel` loading and per-camera LOD residency for browser project
//! packages. Static bases use the combined mesh; animated bases must be a
//! single skinned primitive with a skinned or morph-aware certificate.
use super::super::{
    LodObservation, ModelPart, PartGeometry, ProjectInstance, ProjectModel, SOURCE_BYTES,
};
use super::{
    ProjectTextures, UploadBudget, decode_gltf, empty_part_model, error, parse_animated,
    read_sidecar, select_static_node, upload_animated, upload_static_gltf_nodes,
    upload_static_node_part,
};
use glam::{Mat4, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use voxy_assets::{AssetId, ResourcePackage, SourcePath};
use voxy_model::{
    DEFAULT_MATERIAL_KEY, ImportedGltf, LodModelRecipe, ModelGeometry, ModelImportConfig,
    ModelTexture, StaticTextureBinding, recipe_texture_binding, static_texture_binding,
};
use voxy_render::{
    ImageAsset, ImageLimits, LodAdmissionCandidate, LodArchiveLimits, LodPolicy,
    MorphLodArchiveLimits, ObjAsset, ObjLimits, SceneCamera, SceneGeometry, SceneLodGeometry,
    SceneLodHistory, SceneMesh, SceneRenderer, SceneSkinner, SceneTexture, SkinnedLodError,
    SkinnedLodMesh, plan_lod_admission,
};
use voxy_scene::NodeId;
use wasm_bindgen::JsValue;

const LOD_ARCHIVE_LIMITS: LodArchiveLimits = LodArchiveLimits {
    bytes: 16 * 1024 * 1024,
    positions: 65_536,
    levels: 8,
    indices: 1_572_864,
    cells: 262_144,
};
const LOD_MORPH_ARCHIVE_LIMITS: MorphLodArchiveLimits = MorphLodArchiveLimits {
    bytes: 16 * 1024 * 1024,
    positions: 65_536,
    levels: 8,
    indices: 1_572_864,
    cells: 262_144,
    morphs: 256,
    morph_vectors: 1_500_000,
};
const OBJ_LIMITS: ObjLimits = ObjLimits {
    source_bytes: SOURCE_BYTES,
    attributes: 65_536,
    vertices: 65_536,
    triangles: 65_536,
};
pub(super) const MODEL_LOD_POLICY: LodPolicy = LodPolicy {
    target_pixels: 1.0,
    hysteresis: 0.15,
};

#[derive(Debug)]
pub(crate) enum ProjectLod {
    Static {
        bundle: SceneLodGeometry,
        min: Vec3,
        max: Vec3,
    },
    Skinned {
        source: Arc<SkinnedLodMesh>,
        color: [f32; 4],
    },
}

impl ProjectLod {
    /// The model as it was right after the upload: base level only.
    pub(super) fn share(&self) -> Self {
        match self {
            Self::Static { bundle, min, max } => Self::Static {
                bundle: bundle.share_base(),
                min: *min,
                max: *max,
            },
            Self::Skinned { source, color } => Self::Skinned {
                source: source.clone(),
                color: *color,
            },
        }
    }

    pub(crate) fn is_skinned(&self) -> bool {
        matches!(self, Self::Skinned { .. })
    }

    pub(crate) fn policy() -> (f64, f64) {
        (MODEL_LOD_POLICY.target_pixels, MODEL_LOD_POLICY.hysteresis)
    }

    fn static_base(&self) -> &SceneGeometry {
        match self {
            Self::Static { bundle, .. } => bundle.level(0).expect("validated LOD base"),
            Self::Skinned { .. } => panic!("skinned LOD has no static base bundle"),
        }
    }
}

fn validate_base_extension(base_source: &SourcePath) -> Result<String, JsValue> {
    let extension = std::path::Path::new(base_source.as_str())
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(extension.as_str(), "obj" | "gltf" | "glb") {
        Ok(extension)
    } else {
        Err(error("certified LOD model base must be OBJ, glTF or GLB"))
    }
}

fn mesh_bounds(mesh: &SceneMesh) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for vertex in mesh.vertices() {
        let position = Vec3::from_array(vertex.position);
        min = min.min(position);
        max = max.max(position);
    }
    (min, max)
}

fn decode_recipe_texture(
    package: &ResourcePackage,
    source: &SourcePath,
    sidecar: Option<&ModelImportConfig>,
) -> Result<(ImageAsset, ModelTexture), JsValue> {
    let bytes = package
        .read(&source.observation_id(), SOURCE_BYTES)
        .map_err(|failure| error(format!("model texture: {failure}")))?;
    let image = ImageAsset::decode(&bytes, ImageLimits::default())
        .map_err(|failure| error(format!("model texture: {failure}")))?;
    Ok((image, recipe_texture_binding(sidecar, 0)))
}

fn upload_static_lod(
    mesh: SceneMesh,
    certificate: &[u8],
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    remaining_geometry: &mut UploadBudget,
    texture: Option<Rc<SceneTexture>>,
) -> Result<ProjectModel, JsValue> {
    remaining_geometry.keep_decoded(certificate.len());
    let artifact = voxy_render::decode_lod_archive(certificate, LOD_ARCHIVE_LIMITS)
        .map_err(|failure| error(format!("LOD certificate verification: {failure:?}")))?;
    SceneRenderer::certified_lod_mesh_allocation_bytes(&mesh, &artifact)
        .map_err(|failure| error(format!("LOD base identity: {failure:?}")))?;
    let estimated = SceneRenderer::mesh_allocation_bytes(&mesh);
    remaining_geometry.charge(estimated)?;
    let bundle = renderer
        .upload_streaming_certified_lod_mesh(device, &mesh, Arc::new(artifact))
        .map_err(error)?;
    let actual_base = bundle.level(0).map_or(0, SceneGeometry::allocation_bytes);
    if actual_base > estimated {
        remaining_geometry.charge(actual_base - estimated)?;
    } else {
        remaining_geometry.geometry = remaining_geometry
            .geometry
            .saturating_add(estimated - actual_base);
    }
    let (min, max) = mesh_bounds(&mesh);
    Ok(ProjectModel {
        parts: vec![ModelPart {
            matrix: Mat4::IDENTITY,
            geometry: PartGeometry::Lod,
            texture,
        }],
        animation: None,
        lod: Some(ProjectLod::Static { bundle, min, max }),
        part_lods: BTreeMap::new(),
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "node mesh/certificate, images, texture override, renderer/device/queue and budget are all required"
)]
fn upload_static_part_lod(
    node_index: u32,
    node: &voxy_model::ImportedNode,
    artifact: Arc<voxy_render::CertifiedLodIndexSet>,
    images: &[ImageAsset],
    texture_override: Option<ModelTexture>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    remaining_geometry: &mut UploadBudget,
) -> Result<ProjectModel, JsValue> {
    let mesh = node
        .mesh
        .as_ref()
        .ok_or_else(|| error("missing model part mesh"))?
        .clone();
    SceneRenderer::certified_lod_mesh_allocation_bytes(&mesh, &artifact)
        .map_err(|failure| error(format!("LOD base identity: {failure:?}")))?;
    let estimated = SceneRenderer::mesh_allocation_bytes(&mesh);
    remaining_geometry.charge(estimated)?;
    let bundle = renderer
        .upload_streaming_certified_lod_mesh(device, &mesh, artifact)
        .map_err(error)?;
    let actual_base = bundle.level(0).map_or(0, SceneGeometry::allocation_bytes);
    if actual_base > estimated {
        remaining_geometry.charge(actual_base - estimated)?;
    } else {
        remaining_geometry.geometry = remaining_geometry
            .geometry
            .saturating_add(estimated - actual_base);
    }
    let (min, max) = mesh_bounds(&mesh);
    let node_binding = node.image.map(|image| ModelTexture {
        image,
        sampling: node.sampling,
        use_mips: node.use_mips,
    });
    let mut textures = ProjectTextures::new(renderer, device, queue, images, None);
    let (material, binding) = match texture_override {
        Some(binding) => (DEFAULT_MATERIAL_KEY, Some(binding)),
        None => (node.material.as_str(), node_binding),
    };
    let texture = textures.binding(material, binding)?;
    Ok(ProjectModel {
        parts: vec![ModelPart {
            matrix: Mat4::IDENTITY,
            geometry: PartGeometry::PartLod(node_index),
            texture,
        }],
        animation: None,
        lod: None,
        part_lods: BTreeMap::from([(node_index, ProjectLod::Static { bundle, min, max })]),
    })
}

fn static_mesh_from_sidecar(
    mesh: SceneMesh,
    sidecar: Option<ModelImportConfig>,
) -> Result<SceneMesh, JsValue> {
    match sidecar {
        Some(cfg) => cfg.static_mesh(&mesh).map_err(error),
        None => Ok(mesh),
    }
}

/// Loads a static or skinned certified `.vmodel` recipe from a browser package.
#[expect(
    clippy::too_many_lines,
    reason = "static, skinned and morph-LOD recipe loading share recipe, base, certificate and sidecars"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "package, base path, part selection, renderer/device/queue, budget and skinner are all required"
)]
pub(super) fn load_vmodel(
    package: &ResourcePackage,
    source: &SourcePath,
    part: Option<u32>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    remaining_geometry: &mut UploadBudget,
    skinner: &mut Option<Rc<SceneSkinner>>,
) -> Result<ProjectModel, JsValue> {
    let recipe_sidecar = read_sidecar(package, source)?;
    let bytes = package
        .read(&source.observation_id(), SOURCE_BYTES)
        .map_err(error)?;
    let recipe = LodModelRecipe::parse(&bytes).map_err(error)?;
    let base_source = source
        .sibling(&recipe.base)
        .map_err(|failure| error(format!("model recipe base: {failure}")))?;
    let base_extension = validate_base_extension(&base_source)?;
    let certificate_source = source
        .sibling(&recipe.certificate)
        .map_err(|failure| error(format!("model recipe certificate: {failure}")))?;
    let texture_source = recipe
        .texture
        .as_deref()
        .map(|path| {
            source
                .sibling(path)
                .map_err(|failure| error(format!("model recipe texture: {failure}")))
        })
        .transpose()?;
    let mut part_sources = BTreeMap::new();
    for part in &recipe.parts {
        let certificate = source.sibling(&part.certificate).map_err(|failure| {
            error(format!(
                "model recipe part {} certificate: {failure}",
                part.node
            ))
        })?;
        let texture = part
            .texture
            .as_deref()
            .map(|path| {
                source.sibling(path).map_err(|failure| {
                    error(format!(
                        "model recipe part {} texture: {failure}",
                        part.node
                    ))
                })
            })
            .transpose()?;
        part_sources.insert(part.node, (certificate, texture));
    }
    let base_sidecar = read_sidecar(package, &base_source)?;
    match base_extension.as_str() {
        "obj" => {
            if part.is_some() {
                return Err(error("model part selection requires a glTF hierarchy"));
            }
            if !part_sources.is_empty() {
                return Err(error("model part certificates require a glTF hierarchy"));
            }
            let bytes = package
                .read(&base_source.observation_id(), SOURCE_BYTES)
                .map_err(error)?;
            let obj = ObjAsset::parse(std::str::from_utf8(&bytes).map_err(error)?, OBJ_LIMITS)
                .map_err(error)?;
            let mut images = Vec::new();
            let texture_binding = if let Some(texture_source) = &texture_source {
                let (image, mut binding) =
                    decode_recipe_texture(package, texture_source, base_sidecar.as_ref())?;
                binding.image = images.len();
                images.push(image);
                Some(binding)
            } else {
                None
            };
            let mesh = static_mesh_from_sidecar(obj.mesh, base_sidecar)?;
            let mut textures = ProjectTextures::new(renderer, device, queue, &images, None);
            let texture = textures.binding(DEFAULT_MATERIAL_KEY, texture_binding)?;
            let certificate = package
                .read(&certificate_source.observation_id(), SOURCE_BYTES)
                .map_err(error)?;
            upload_static_lod(
                mesh,
                &certificate,
                renderer,
                device,
                remaining_geometry,
                texture,
            )
        }
        "gltf" | "glb" => {
            let (raw, imported) = decode_gltf(package, &base_source)?;
            match imported {
                ImportedGltf::Static {
                    mesh,
                    mut nodes,
                    mut images,
                } => {
                    // The base sidecar belongs to the certified base asset;
                    // apply it to node meshes/sampling before selecting one
                    // part or resolving the whole-model texture binding.
                    if let Some(cfg) = base_sidecar.as_ref() {
                        for node in &mut nodes {
                            node.local.translation = cfg.translation(node.local.translation);
                            if let Some(mesh) = &node.mesh {
                                node.mesh = Some(cfg.static_mesh(mesh).map_err(error)?);
                            }
                        }
                        cfg.apply_to_nodes(&mut nodes);
                    }
                    if let Some(part) = part {
                        return match select_static_node(&nodes, part)? {
                            voxy_model::StaticPart::Empty => Ok(empty_part_model()),
                            voxy_model::StaticPart::Mesh(node) => {
                                if let Some((part_certificate, part_texture)) =
                                    part_sources.get(&part)
                                {
                                    let mut texture_override = None;
                                    if let Some(part_texture) = part_texture {
                                        let (image, mut binding) = decode_recipe_texture(
                                            package,
                                            part_texture,
                                            base_sidecar.as_ref(),
                                        )?;
                                        binding.image = images.len();
                                        images.push(image);
                                        texture_override = Some(binding);
                                    }
                                    let certificate = package
                                        .read(&part_certificate.observation_id(), SOURCE_BYTES)
                                        .map_err(error)?;
                                    remaining_geometry.keep_decoded(certificate.len());
                                    let artifact = voxy_render::decode_lod_archive(
                                        &certificate,
                                        LOD_ARCHIVE_LIMITS,
                                    )
                                    .map_err(|failure| {
                                        error(format!("model part {part} certificate: {failure:?}"))
                                    })?;
                                    upload_static_part_lod(
                                        part,
                                        node,
                                        Arc::new(artifact),
                                        &images,
                                        texture_override,
                                        renderer,
                                        device,
                                        queue,
                                        remaining_geometry,
                                    )
                                } else {
                                    upload_static_node_part(
                                        node,
                                        None,
                                        &images,
                                        renderer,
                                        device,
                                        queue,
                                        remaining_geometry,
                                    )
                                }
                            }
                        };
                    }
                    let texture_binding = if let Some(texture_source) = &texture_source {
                        let (image, mut binding) =
                            decode_recipe_texture(package, texture_source, base_sidecar.as_ref())?;
                        binding.image = images.len();
                        images.push(image);
                        Some(binding)
                    } else {
                        match static_texture_binding(&nodes) {
                            StaticTextureBinding::Single(binding) => {
                                if images.get(binding.image).is_none() {
                                    return Err(error("model texture image is missing"));
                                }
                                Some(binding)
                            }
                            StaticTextureBinding::Multiple => {
                                // One certified mesh cannot carry multiple base
                                // textures: keep grouped per-node base draws
                                // with their textures (bounded LOD0 fallback).
                                return upload_static_gltf_nodes(
                                    nodes,
                                    &images,
                                    None,
                                    renderer,
                                    device,
                                    queue,
                                    remaining_geometry,
                                );
                            }
                            StaticTextureBinding::None => None,
                        }
                    };
                    let mut textures = ProjectTextures::new(renderer, device, queue, &images, None);
                    let texture = textures.binding(DEFAULT_MATERIAL_KEY, texture_binding)?;
                    let mesh = static_mesh_from_sidecar(mesh, base_sidecar)?;
                    let certificate = package
                        .read(&certificate_source.observation_id(), SOURCE_BYTES)
                        .map_err(error)?;
                    upload_static_lod(
                        mesh,
                        &certificate,
                        renderer,
                        device,
                        remaining_geometry,
                        texture,
                    )
                }
                ImportedGltf::Animated { buffers, images } => {
                    if part.is_some() {
                        return Err(error("animated models require a whole-model owner"));
                    }
                    if !part_sources.is_empty() {
                        return Err(error("model part certificates require a static glTF base"));
                    }
                    if texture_source.is_some() {
                        return Err(error("model texture binding requires a static base"));
                    }
                    let mut model = parse_animated(&raw, &buffers)?;
                    let encoded = raw.len() + buffers.iter().map(Vec::len).sum::<usize>();
                    if let Some(cfg) = base_sidecar {
                        cfg.apply_to_primitives(&mut model.primitives);
                    }
                    if model.primitives.len() != 1 {
                        return Err(error("skeletal LOD requires one primitive"));
                    }
                    let ModelGeometry::Skinned(skinned_mesh) = &model.primitives[0].geometry else {
                        return Err(error("animated LOD requires a skinned primitive"));
                    };
                    let certificate = package
                        .read(&certificate_source.observation_id(), SOURCE_BYTES)
                        .map_err(error)?;
                    remaining_geometry.keep_decoded(encoded + certificate.len());
                    let source_lod = if model.has_morph() {
                        let names = model
                            .morph_target_names(0)
                            .map_err(|failure| error(format!("morph LOD schema: {failure}")))?;
                        let morph = model
                            .morph_source(0)
                            .map_err(|failure| error(format!("morph LOD source: {failure}")))?
                            .ok_or_else(|| error("morph LOD requires a morph source"))?;
                        voxy_render::decode_skinned_morph_lod_archive(
                            Arc::new(skinned_mesh.clone()),
                            Arc::new(morph),
                            &names,
                            &certificate,
                            LOD_MORPH_ARCHIVE_LIMITS,
                        )
                        .map_err(|failure| error(format!("skeletal LOD verification: {failure}")))?
                    } else {
                        voxy_render::decode_skinned_lod_archive(
                            Arc::new(skinned_mesh.clone()),
                            &certificate,
                            LOD_ARCHIVE_LIMITS,
                        )
                        .map_err(|failure| error(format!("skeletal LOD verification: {failure}")))?
                    };
                    let palette = model
                        .skin_matrices(&model.skeleton.bind_pose())
                        .map_err(|failure| error(format!("skeletal LOD palette: {failure}")))?;
                    if model.has_morph() {
                        let frame = model
                            .bind_frame()
                            .map_err(|failure| error(format!("skeletal LOD palette: {failure}")))?;
                        let weights = model
                            .frame_weights(&frame)
                            .map_err(|failure| error(format!("skeletal LOD palette: {failure}")))?;
                        let bind_weights = weights.first().map_or(&[][..], Vec::as_slice);
                        if let Err(failure) =
                            source_lod.prepare_morph(&palette, Mat4::IDENTITY, bind_weights)
                        {
                            if !matches!(failure, SkinnedLodError::MorphWeightOutOfBounds) {
                                return Err(error(format!("skeletal LOD palette: {failure}")));
                            }
                            // Authored defaults outside the certified bound force
                            // LOD0 at runtime; still validate the morph/skin path.
                            let zeros = vec![0.0_f32; bind_weights.len()];
                            source_lod
                                .prepare_morph(&palette, Mat4::IDENTITY, &zeros)
                                .map_err(|failure| {
                                    error(format!("skeletal LOD palette: {failure}"))
                                })?;
                        }
                    } else {
                        source_lod
                            .prepare(&palette, Mat4::IDENTITY)
                            .map_err(|failure| error(format!("skeletal LOD palette: {failure}")))?;
                    }
                    if let Some(cfg) = recipe_sidecar {
                        cfg.apply_to_primitives(&mut model.primitives);
                    }
                    let color = model.primitives[0].color;
                    let mut textures = ProjectTextures::new(renderer, device, queue, &images, None);
                    let mut project =
                        upload_animated(model, &mut textures, remaining_geometry, skinner)?;
                    project.lod = Some(ProjectLod::Skinned {
                        source: Arc::new(source_lod),
                        color,
                    });
                    Ok(project)
                }
            }
        }
        _ => Err(error("certified LOD model base must be OBJ, glTF or GLB")),
    }
}

/// Selects this camera's certified static level and falls back to base on any
/// query or residency failure, updating the per-instance history like native.
pub(crate) fn select_geometry<'a>(
    lod: &'a ProjectLod,
    camera: Option<SceneCamera>,
    world: Mat4,
    viewport: [u32; 2],
    history: &mut SceneLodHistory,
) -> Option<&'a SceneGeometry> {
    let (bundle, min, max) = match lod {
        ProjectLod::Static { bundle, min, max } => (bundle, min, max),
        ProjectLod::Skinned { .. } => return None,
    };
    if let Some(camera) = camera
        && let Ok(bounds) = camera.lod_bounds(world, *min, *max)
        && let Ok((_, geometry)) =
            bundle.select_with_history(camera, bounds, viewport, MODEL_LOD_POLICY, history)
    {
        return Some(geometry);
    }
    history.reset();
    Some(lod.static_base())
}

fn static_lod<'a>(
    models: &'a BTreeMap<AssetId, ProjectModel>,
    part_models: &'a BTreeMap<(AssetId, u32), ProjectModel>,
    asset: &AssetId,
    part: Option<u32>,
) -> Option<&'a ProjectLod> {
    match part {
        None => models
            .get(asset)
            .and_then(|model| model.lod.as_ref())
            .filter(|lod| matches!(lod, ProjectLod::Static { .. })),
        Some(node) => part_models
            .get(&(asset.clone(), node))
            .and_then(|model| model.part_lods.get(&node)),
    }
}

fn static_lod_mut<'a>(
    models: &'a mut BTreeMap<AssetId, ProjectModel>,
    part_models: &'a mut BTreeMap<(AssetId, u32), ProjectModel>,
    asset: &AssetId,
    part: Option<u32>,
) -> Option<&'a mut ProjectLod> {
    match part {
        None => models
            .get_mut(asset)
            .and_then(|model| model.lod.as_mut())
            .filter(|lod| matches!(lod, ProjectLod::Static { .. })),
        Some(node) => part_models
            .get_mut(&(asset.clone(), node))
            .and_then(|model| model.part_lods.get_mut(&node)),
    }
}

/// Admits optional index levels for static LOD models (whole and per-part)
/// against remaining browser model-geometry headroom, evicts unrequested
/// levels and leaves the draw pass to select the resident level per instance.
#[expect(
    clippy::too_many_arguments,
    reason = "browser LOD admission joins the frame camera, whole/part models and geometry budget"
)]
#[expect(
    clippy::too_many_lines,
    reason = "per-instance requests, eviction and streaming admission share one budget pass"
)]
pub(crate) fn select_lod(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    models: &mut BTreeMap<AssetId, ProjectModel>,
    part_models: &mut BTreeMap<(AssetId, u32), ProjectModel>,
    instances: &[ProjectInstance],
    worlds: &[Option<Mat4>],
    histories: &mut BTreeMap<NodeId, SceneLodHistory>,
    observations: &mut BTreeMap<NodeId, LodObservation>,
    remaining_geometry: &mut u64,
    camera: Option<SceneCamera>,
    viewport: [u32; 2],
) -> Result<(), JsValue> {
    observations.clear();
    let any_static = models
        .values()
        .any(|model| matches!(model.lod, Some(ProjectLod::Static { .. })))
        || part_models.values().any(|model| {
            model
                .part_lods
                .values()
                .any(|lod| matches!(lod, ProjectLod::Static { .. }))
        });
    if !any_static {
        return Ok(());
    }
    let mut requested = BTreeMap::<(AssetId, Option<u32>), BTreeSet<usize>>::new();
    for (instance, world) in instances.iter().zip(worlds) {
        let Some(world) = *world else { continue };
        let Some(lod) = static_lod(models, part_models, &instance.asset, instance.part) else {
            continue;
        };
        let ProjectLod::Static { bundle, min, max } = lod else {
            continue;
        };
        let model = match instance.part {
            None => &models[&instance.asset],
            Some(node) => &part_models[&(instance.asset.clone(), node)],
        };
        let previous = histories
            .get(&instance.owner)
            .and_then(SceneLodHistory::previous);
        let levels = requested
            .entry((instance.asset.clone(), instance.part))
            .or_default();
        let mut observation = None;
        for part in &model.parts {
            let matches_lod = match (&part.geometry, instance.part) {
                (PartGeometry::Lod, None) => true,
                (PartGeometry::PartLod(node), Some(part)) => *node == part,
                _ => false,
            };
            if !matches_lod {
                continue;
            }
            let model_world = world * part.matrix;
            let mut desired = 0;
            let mut level_errors_px = Vec::new();
            if let Some(camera) = camera
                && let Ok(bounds) = camera.lod_bounds(model_world, *min, *max)
                && let Ok(Some(pixels)) =
                    camera.lod_pixel_scale(bounds.view_min, bounds.view_max, viewport)
            {
                level_errors_px = (0..bundle.level_count())
                    .map(|index| {
                        bundle.level_metadata(index).map_or(0.0, |metadata| {
                            metadata.object_error * bounds.error_scale * pixels
                        })
                    })
                    .collect();
                desired = bundle
                    .desired_level_for_camera(camera, bounds, viewport, MODEL_LOD_POLICY, previous)
                    .unwrap_or(0);
            }
            levels.insert(desired);
            observation = Some(LodObservation {
                desired,
                level_errors_px,
            });
        }
        if let Some(observation) = observation {
            observations.insert(instance.owner, observation);
        }
    }

    let mut resident_optional = 0_u64;
    for model in models.values() {
        if let Some(ProjectLod::Static { bundle, .. }) = &model.lod {
            let base = bundle.level(0).map_or(0, SceneGeometry::allocation_bytes);
            resident_optional =
                resident_optional.saturating_add(bundle.allocation_bytes().saturating_sub(base));
        }
    }
    for model in part_models.values() {
        for lod in model.part_lods.values() {
            if let ProjectLod::Static { bundle, .. } = lod {
                let base = bundle.level(0).map_or(0, SceneGeometry::allocation_bytes);
                resident_optional = resident_optional
                    .saturating_add(bundle.allocation_bytes().saturating_sub(base));
            }
        }
    }
    let base_headroom = remaining_geometry.saturating_add(resident_optional);
    let mut candidates = Vec::new();
    for ((asset, part), levels) in &requested {
        let Some(ProjectLod::Static { bundle, .. }) = static_lod(models, part_models, asset, *part)
        else {
            continue;
        };
        let Some(base) = bundle.level_metadata(0) else {
            continue;
        };
        for (round, &level) in levels.iter().rev().filter(|&&level| level != 0).enumerate() {
            let Some(metadata) = bundle.level_metadata(level) else {
                continue;
            };
            let bytes = u64::from(metadata.index_count) * 4;
            let saved = u64::from(base.index_count.saturating_sub(metadata.index_count));
            candidates.push(LodAdmissionCandidate {
                round,
                key: (asset.clone(), *part),
                level,
                bytes,
                saved,
                resident: bundle.level(level).is_some(),
            });
        }
    }
    let plan = plan_lod_admission(&mut candidates, base_headroom);
    let mut admitted = BTreeMap::<(AssetId, Option<u32>), BTreeSet<usize>>::new();
    for (key, level) in plan.admitted {
        admitted.entry(key).or_default().insert(level);
    }
    let empty = BTreeSet::new();
    for (asset, model) in models.iter_mut() {
        let Some(ProjectLod::Static { bundle, .. }) = model.lod.as_mut() else {
            continue;
        };
        for index in 1..bundle.level_count() {
            if !admitted
                .get(&(asset.clone(), None))
                .unwrap_or(&empty)
                .contains(&index)
            {
                let before = bundle.allocation_bytes();
                let _ = bundle.evict_level(index);
                let after = bundle.allocation_bytes();
                *remaining_geometry =
                    remaining_geometry.saturating_add(before.saturating_sub(after));
            }
        }
    }
    for ((asset, node), model) in part_models.iter_mut() {
        for lod in model.part_lods.values_mut() {
            let ProjectLod::Static { bundle, .. } = lod else {
                continue;
            };
            for index in 1..bundle.level_count() {
                if !admitted
                    .get(&(asset.clone(), Some(*node)))
                    .unwrap_or(&empty)
                    .contains(&index)
                {
                    let before = bundle.allocation_bytes();
                    let _ = bundle.evict_level(index);
                    let after = bundle.allocation_bytes();
                    *remaining_geometry =
                        remaining_geometry.saturating_add(before.saturating_sub(after));
                }
            }
        }
    }
    for (key, levels) in &admitted {
        let Some(ProjectLod::Static { bundle, .. }) =
            static_lod_mut(models, part_models, &key.0, key.1)
        else {
            continue;
        };
        for &level in levels {
            let before = bundle.allocation_bytes();
            let bundle_budget = before.saturating_add(*remaining_geometry);
            if renderer
                .ensure_lod_level(device, bundle, level, bundle_budget)
                .unwrap_or(false)
            {
                let after = bundle.allocation_bytes();
                *remaining_geometry =
                    remaining_geometry.saturating_sub(after.saturating_sub(before));
            }
        }
    }
    Ok(())
}
