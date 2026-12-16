//! Certified `.vmodel` loading and per-camera LOD residency for browser project
//! packages. Static bases use the combined mesh; animated bases must be a
//! single skinned primitive with a skinned or morph-aware certificate.
use super::super::{
    LodObservation, ModelPart, PartGeometry, ProjectInstance, ProjectModel, SOURCE_BYTES,
};
use super::{
    ProjectTextures, UploadBudget, decode_gltf, empty_part_model, error, parse_animated,
    read_sidecar, select_static_node, upload_animated, upload_static_node_part,
};
use crate::{LodAdmissionCandidate, plan_lod_admission};
use glam::{Mat4, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxy_assets::{AssetId, ResourcePackage, SourcePath};
use voxy_model::{ImportedGltf, ModelGeometry, ModelImportConfig};
use voxy_render::{
    LodArchiveLimits, LodPolicy, MorphLodArchiveLimits, ObjAsset, ObjLimits, SceneCamera,
    SceneGeometry, SceneLodGeometry, SceneLodHistory, SceneMesh, SceneRenderer, SceneSkinner,
    SkinnedLodError, SkinnedLodMesh,
};
use voxy_scene::NodeId;
use wasm_bindgen::JsValue;

const MAX_RECIPE_BYTES: usize = 4096;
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

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LodModelRecipe {
    version: u32,
    base: String,
    certificate: String,
}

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

fn parse_recipe(bytes: &[u8]) -> Result<LodModelRecipe, JsValue> {
    if bytes.len() > MAX_RECIPE_BYTES {
        return Err(error("model recipe byte budget exceeded"));
    }
    let recipe: LodModelRecipe = serde_json::from_slice(bytes).map_err(error)?;
    if recipe.version != 1 {
        return Err(error("unsupported model recipe version"));
    }
    Ok(recipe)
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

fn upload_static_lod(
    mesh: SceneMesh,
    certificate: &[u8],
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    remaining_geometry: &mut UploadBudget,
) -> Result<ProjectModel, JsValue> {
    let artifact = voxy_render::decode_lod_archive(certificate, LOD_ARCHIVE_LIMITS)
        .map_err(|failure| error(format!("LOD certificate verification: {failure:?}")))?;
    SceneRenderer::certified_lod_mesh_allocation_bytes(&mesh, &artifact)
        .map_err(|failure| error(format!("LOD base identity: {failure:?}")))?;
    let estimated = SceneRenderer::mesh_allocation_bytes(&mesh);
    remaining_geometry.geometry = remaining_geometry
        .geometry
        .checked_sub(estimated)
        .ok_or_else(|| error("browser project geometry budget exceeded"))?;
    let bundle = renderer
        .upload_streaming_certified_lod_mesh(device, &mesh, Arc::new(artifact))
        .map_err(error)?;
    let actual_base = bundle.level(0).map_or(0, SceneGeometry::allocation_bytes);
    if actual_base > estimated {
        remaining_geometry.geometry = remaining_geometry
            .geometry
            .checked_sub(actual_base - estimated)
            .ok_or_else(|| error("browser project geometry budget exceeded"))?;
    } else {
        remaining_geometry.geometry = remaining_geometry
            .geometry
            .saturating_add(estimated - actual_base);
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for vertex in mesh.vertices() {
        let position = Vec3::from_array(vertex.position);
        min = min.min(position);
        max = max.max(position);
    }
    Ok(ProjectModel {
        parts: vec![ModelPart {
            matrix: Mat4::IDENTITY,
            geometry: PartGeometry::Lod,
            texture: None,
        }],
        animation: None,
        lod: Some(ProjectLod::Static { bundle, min, max }),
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
    skinner: &mut Option<SceneSkinner>,
) -> Result<ProjectModel, JsValue> {
    let recipe_sidecar = read_sidecar(package, source)?;
    let bytes = package
        .read(&source.observation_id(), SOURCE_BYTES)
        .map_err(error)?;
    let recipe = parse_recipe(&bytes)?;
    let base_source = source
        .sibling(&recipe.base)
        .map_err(|failure| error(format!("model recipe base: {failure}")))?;
    let base_extension = validate_base_extension(&base_source)?;
    let certificate_source = source
        .sibling(&recipe.certificate)
        .map_err(|failure| error(format!("model recipe certificate: {failure}")))?;
    let base_sidecar = read_sidecar(package, &base_source)?;
    match base_extension.as_str() {
        "obj" => {
            if part.is_some() {
                return Err(error("model part selection requires a glTF hierarchy"));
            }
            let bytes = package
                .read(&base_source.observation_id(), SOURCE_BYTES)
                .map_err(error)?;
            let obj = ObjAsset::parse(std::str::from_utf8(&bytes).map_err(error)?, OBJ_LIMITS)
                .map_err(error)?;
            let mesh = static_mesh_from_sidecar(obj.mesh, base_sidecar)?;
            let certificate = package
                .read(&certificate_source.observation_id(), SOURCE_BYTES)
                .map_err(error)?;
            upload_static_lod(mesh, &certificate, renderer, device, remaining_geometry)
        }
        "gltf" | "glb" => {
            let (raw, imported) = decode_gltf(package, &base_source)?;
            match imported {
                ImportedGltf::Static {
                    mesh,
                    mut nodes,
                    images,
                } => {
                    if let Some(part) = part {
                        // The base sidecar belongs to the certified base asset;
                        // apply it to node meshes/sampling before selecting one
                        // part so node geometry matches the native player.
                        if let Some(cfg) = base_sidecar {
                            for node in &mut nodes {
                                node.local.translation = cfg.translation(node.local.translation);
                                if let Some(mesh) = &node.mesh {
                                    node.mesh = Some(cfg.static_mesh(mesh).map_err(error)?);
                                }
                            }
                            cfg.apply_to_nodes(&mut nodes);
                        }
                        return match select_static_node(&nodes, part)? {
                            voxy_model::StaticPart::Empty => Ok(empty_part_model()),
                            voxy_model::StaticPart::Mesh(node) => upload_static_node_part(
                                node,
                                None,
                                &images,
                                renderer,
                                device,
                                queue,
                                remaining_geometry,
                            ),
                        };
                    }
                    let mesh = static_mesh_from_sidecar(mesh, base_sidecar)?;
                    let certificate = package
                        .read(&certificate_source.observation_id(), SOURCE_BYTES)
                        .map_err(error)?;
                    upload_static_lod(mesh, &certificate, renderer, device, remaining_geometry)
                }
                ImportedGltf::Animated { buffers, images } => {
                    if part.is_some() {
                        return Err(error("animated models require a whole-model owner"));
                    }
                    let mut model = parse_animated(&raw, &buffers)?;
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

/// Admits optional index levels for static LOD models against remaining
/// browser model-geometry headroom, evicts unrequested levels and leaves the
/// draw pass to select the resident level per instance.
#[expect(
    clippy::too_many_arguments,
    reason = "browser LOD admission joins the frame camera, package models and geometry budget"
)]
#[expect(
    clippy::too_many_lines,
    reason = "per-instance requests, eviction and streaming admission share one budget pass"
)]
pub(crate) fn select_lod(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    models: &mut BTreeMap<AssetId, ProjectModel>,
    instances: &[ProjectInstance],
    worlds: &[Option<Mat4>],
    histories: &mut BTreeMap<NodeId, SceneLodHistory>,
    observations: &mut BTreeMap<NodeId, LodObservation>,
    remaining_geometry: &mut u64,
    camera: Option<SceneCamera>,
    viewport: [u32; 2],
) -> Result<(), JsValue> {
    observations.clear();
    if !models
        .values()
        .any(|model| matches!(model.lod, Some(ProjectLod::Static { .. })))
    {
        return Ok(());
    }
    let mut requested = BTreeMap::<AssetId, BTreeSet<usize>>::new();
    for (instance, world) in instances.iter().zip(worlds) {
        if instance.part.is_some() {
            // Selected node parts use base geometry and never request LOD levels.
            continue;
        }
        let Some(world) = *world else { continue };
        let Some(model) = models.get(&instance.asset) else {
            continue;
        };
        let Some(ProjectLod::Static { bundle, min, max }) = model.lod.as_ref() else {
            continue;
        };
        let previous = histories
            .get(&instance.owner)
            .and_then(SceneLodHistory::previous);
        let levels = requested.entry(instance.asset.clone()).or_default();
        let mut observation = None;
        for part in &model.parts {
            if !matches!(part.geometry, PartGeometry::Lod) {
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
    let base_headroom = remaining_geometry.saturating_add(resident_optional);
    let mut candidates = Vec::new();
    for (asset, levels) in &requested {
        let Some(ProjectLod::Static { bundle, .. }) =
            models.get(asset).and_then(|model| model.lod.as_ref())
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
                asset: asset.0.clone(),
                level,
                bytes,
                saved,
                resident: bundle.level(level).is_some(),
            });
        }
    }
    let plan = plan_lod_admission(&mut candidates, base_headroom);
    let mut admitted = BTreeMap::<AssetId, BTreeSet<usize>>::new();
    for (asset, level) in plan.admitted {
        admitted.entry(AssetId(asset)).or_default().insert(level);
    }
    for (asset, model) in models.iter_mut() {
        let Some(ProjectLod::Static { bundle, .. }) = model.lod.as_mut() else {
            continue;
        };
        for index in 1..bundle.level_count() {
            if !admitted
                .get(asset)
                .is_some_and(|levels| levels.contains(&index))
            {
                let before = bundle.allocation_bytes();
                let _ = bundle.evict_level(index);
                let after = bundle.allocation_bytes();
                *remaining_geometry =
                    remaining_geometry.saturating_add(before.saturating_sub(after));
            }
        }
    }
    for (asset, levels) in &admitted {
        let Some(ProjectLod::Static { bundle, .. }) =
            models.get_mut(asset).and_then(|model| model.lod.as_mut())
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
