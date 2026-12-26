//! Project model upload (OBJ, glTF, `.vmodel` LOD/skinned) and sidecar
//! texture/placement resolution for the standalone renderer.

use super::{
    ModelKey, UploadedModel, UploadedPart, load_optional_model_sidecar, upload_geometry,
    upload_static_lod,
};
use crate::loader::lod::StaticLodAsset;
use crate::loader::store::ReadSource;
use glam::Mat4;
use std::sync::Arc;
use voxy_assets::{AssetId, AssetLocations, SourcePath};
use voxy_model::{ImportedGltf, ModelAsset};
use voxy_render::{ObjAsset, ObjLimits, SceneMesh, SceneRenderer, SceneVisibilityMesh};

#[expect(
    clippy::too_many_arguments,
    reason = "model upload joins project inputs, simulation resources and GPU handles"
)]
pub(super) fn upload_project_model(
    provider: &impl ReadSource,
    assets: &AssetLocations,
    skin_resource: Option<&Arc<crate::loader::models::Skin>>,
    lod_resource: Option<&Arc<StaticLodAsset>>,
    key: &ModelKey,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let (model_id, selected) = key;
    let source = assets
        .source(&AssetId(model_id.to_owned()))
        .ok_or_else(|| format!("unresolved model asset {model_id}"))?;
    let ext = std::path::Path::new(source.as_str())
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "vmodel" {
        if let Some(skin) = skin_resource {
            let skinned_lod = skin
                .skinned_lod
                .clone()
                .ok_or_else(|| format!("model {model_id}: missing certified skinned LOD source"))?;
            let mut uploaded = upload_animated_model(
                skin.asset.clone(),
                &skin.images,
                None,
                renderer,
                device,
                queue,
            )?;
            uploaded.skinned_lod = Some(skinned_lod);
            return Ok(uploaded);
        }
        if let Some(asset) = lod_resource {
            return upload_static_lod(asset, *selected, renderer, device, queue);
        }
        let loaded = crate::loader::lod::load_lod_model(provider, source)
            .map_err(|error| format!("model {model_id}: {error}"))?;
        return match loaded {
            crate::loader::lod::LoadedLodModel::Static(asset) => {
                upload_static_lod(&asset, *selected, renderer, device, queue)
            }
            crate::loader::lod::LoadedLodModel::Skinned(asset) => {
                let mut uploaded = upload_animated_model(
                    asset.model,
                    &asset.images,
                    None,
                    renderer,
                    device,
                    queue,
                )?;
                uploaded.skinned_lod = Some(asset.lod);
                Ok(uploaded)
            }
        };
    }
    let sidecar = load_optional_model_sidecar(provider, source)?;
    if let Some(skin) = skin_resource {
        return upload_animated_model(
            skin.asset.clone(),
            &skin.images,
            sidecar,
            renderer,
            device,
            queue,
        );
    }
    if ext == "obj" {
        if selected.is_some() {
            return Err("model part selection requires a glTF hierarchy".into());
        }
        let limits = ObjLimits::default();
        let raw = provider.read(&source.observation_id(), limits.source_bytes)?;
        let text = std::str::from_utf8(&raw).map_err(|e| e.to_string())?;
        let obj = ObjAsset::parse(text, limits).map_err(|e| e.to_string())?;
        return upload_static_mesh(obj.mesh, sidecar, renderer, device);
    }
    upload_gltf_model(
        provider, source, *selected, sidecar, renderer, device, queue,
    )
}

fn upload_static_mesh(
    mut mesh: SceneMesh,
    sidecar: Option<crate::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
) -> Result<UploadedModel, String> {
    if let Some(cfg) = sidecar {
        mesh = cfg.static_mesh(&mesh).map_err(|e| e.to_string())?;
    }
    let geometry = upload_geometry(renderer, device, &mesh, true)?;
    let visibility = SceneVisibilityMesh::new(&mesh);
    Ok(UploadedModel {
        animated: None,
        animated_textures: Vec::new(),
        skinned_lod: None,
        parts: vec![UploadedPart {
            local: Mat4::IDENTITY,
            geometry,
            visibility,
            texture: None,
        }],
    })
}

fn upload_gltf_model(
    provider: &impl ReadSource,
    source: &SourcePath,
    selected: Option<u32>,
    sidecar: Option<crate::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let (_, imported) = crate::loader::models::read_gltf(provider, source)?;
    match imported {
        ImportedGltf::Static {
            mesh,
            mut nodes,
            images,
        } => {
            if let Some(index) = selected {
                let node = select_model_part(&mut nodes, index)?;
                return upload_static_gltf_nodes(
                    std::slice::from_ref(node),
                    &images,
                    sidecar,
                    renderer,
                    device,
                    queue,
                );
            }
            // Whole untextured models in Play use the importer's combined mesh.
            // Its normals include the normalized inverse-transpose even for an
            // identity node. Raw node normals can yield different final pixels.
            if nodes.iter().all(|node| node.image.is_none()) {
                return upload_static_mesh(mesh, sidecar, renderer, device);
            }
            upload_static_gltf_nodes(&nodes, &images, sidecar, renderer, device, queue)
        }
        ImportedGltf::Animated { .. } => {
            Err("animated model was not admitted by simulation".into())
        }
    }
}

fn upload_animated_model(
    parsed: Arc<ModelAsset>,
    images: &[voxy_render::ImageAsset],
    sidecar: Option<crate::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let mut animated_textures = Vec::with_capacity(parsed.primitives.len());
    for primitive in &parsed.primitives {
        let Some((image_index, sampling, use_mips)) =
            resolved_animated_texture(primitive, sidecar.as_ref())
        else {
            animated_textures.push(None);
            continue;
        };
        let image = images
            .get(image_index)
            .ok_or("animated model texture image is missing")?;
        let texture = if use_mips {
            renderer.upload_image_mips(device, queue, &image.mip_chain(), sampling)
        } else {
            renderer.upload_image(device, queue, image, sampling)
        }
        .map_err(|e| e.to_string())?;
        animated_textures.push(Some(Arc::new(texture)));
    }
    Ok(UploadedModel {
        parts: Vec::new(),
        animated: Some(parsed),
        animated_textures,
        skinned_lod: None,
    })
}

pub(super) fn select_model_part(
    nodes: &mut [voxy_model::ImportedNode],
    index: u32,
) -> Result<&voxy_model::ImportedNode, String> {
    let position = usize::try_from(index).map_err(|_| format!("missing model part {index}"))?;
    // In-range non-mesh nodes (hierarchy containers/helpers) draw nothing,
    // matching editor expanded hierarchies and browser part selection.
    let node = nodes
        .get_mut(position)
        .ok_or_else(|| format!("missing model part {index}"))?;
    // The scene hierarchy already applies this node's authored local transform.
    node.parent = None;
    node.local = Default::default();
    Ok(node)
}

pub(super) fn upload_static_gltf_nodes(
    nodes: &[voxy_model::ImportedNode],
    images: &[voxy_render::ImageAsset],
    sidecar: Option<crate::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let mut worlds: Vec<Mat4> = Vec::with_capacity(nodes.len());
    let mut parts = Vec::new();
    for node in nodes {
        let local = match sidecar {
            // The editor scales node offsets with the same sidecar; keep static
            // glTF hierarchy placement identical between Play and standalone.
            Some(cfg) => sidecar_node_local(node, cfg)?,
            None => node.local.matrix().map_err(|e| e.to_string())?,
        };
        let world = node.parent.map_or(local, |p| worlds[p] * local);
        worlds.push(world);
        let Some(raw_mesh) = &node.mesh else {
            continue;
        };
        let mesh = match sidecar {
            Some(cfg) => cfg.static_mesh(raw_mesh).map_err(|e| e.to_string())?,
            None => raw_mesh.clone(),
        };
        let texture_binding = resolved_static_texture(node, sidecar.as_ref());
        // Generated levels are only valid for known opaque draws. Keep exact
        // geometry whenever the bound image contains cutouts or transparency.
        let automatic = texture_binding.is_none_or(|(image, _, _)| {
            images.get(image).is_some_and(|image| {
                image
                    .rgba()
                    .chunks_exact(4)
                    .all(|pixel| pixel[3] == u8::MAX)
            })
        });
        let geometry = upload_geometry(renderer, device, &mesh, automatic)?;
        let visibility = SceneVisibilityMesh::new(&mesh);
        let texture = if let Some((img_idx, sampling, use_mips)) = texture_binding
            && let Some(img) = images.get(img_idx)
        {
            let texture = if use_mips {
                renderer.upload_image_mips(device, queue, &img.mip_chain(), sampling)
            } else {
                renderer.upload_image(device, queue, img, sampling)
            }
            .map_err(|e| e.to_string())?;
            Some(Arc::new(texture))
        } else {
            None
        };
        parts.push(UploadedPart {
            local: world,
            geometry,
            visibility,
            texture,
        });
    }
    Ok(UploadedModel {
        parts,
        animated: None,
        animated_textures: Vec::new(),
        skinned_lod: None,
    })
}

/// Resolves one texture binding against optional model-wide/per-material sidecar settings.
///
/// `None` when the binding has no base-color image. With a sidecar the material key
/// selects its override (field-by-field fallback to model-wide); without one the
/// glTF-authored sampling is retained.
fn resolved_texture_binding(
    material: &str,
    image: Option<usize>,
    sampling: voxy_render::TextureSampling,
    use_mips: bool,
    sidecar: Option<&voxy_model::ModelImportConfig>,
) -> Option<(usize, voxy_render::TextureSampling, bool)> {
    let image = image?;
    let texture = voxy_model::ModelTexture {
        image,
        sampling,
        use_mips,
    };
    let texture = sidecar.map_or(texture, |cfg| cfg.resolve_texture(material, texture));
    Some((texture.image, texture.sampling, texture.use_mips))
}

pub(super) fn resolved_static_texture(
    node: &voxy_model::ImportedNode,
    sidecar: Option<&voxy_model::ModelImportConfig>,
) -> Option<(usize, voxy_render::TextureSampling, bool)> {
    resolved_texture_binding(
        &node.material,
        node.image,
        node.sampling,
        node.use_mips,
        sidecar,
    )
}

pub(super) fn resolved_animated_texture(
    primitive: &voxy_model::ModelPrimitive,
    sidecar: Option<&voxy_model::ModelImportConfig>,
) -> Option<(usize, voxy_render::TextureSampling, bool)> {
    let texture = primitive.base_color_texture?;
    resolved_texture_binding(
        &primitive.material,
        Some(texture.image),
        texture.sampling,
        texture.use_mips,
        sidecar,
    )
}

/// Applies the model sidecar to a static glTF node exactly like the editor:
/// uniform scale on the offset, then the optional Y/Z swap.
pub(super) fn sidecar_node_local(
    node: &voxy_model::ImportedNode,
    cfg: crate::loader::StandaloneModelImport,
) -> Result<Mat4, String> {
    let mut local = node.local;
    local.translation = cfg.translation(local.translation);
    local.matrix().map_err(|e| e.to_string())
}
