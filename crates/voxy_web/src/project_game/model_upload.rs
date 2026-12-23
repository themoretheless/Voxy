//! GPU resources shared across instances of a packaged model.
use super::{
    GEOMETRY_BYTES, ModelPart, PartGeometry, ProjectModel, SOURCE_BYTES, StaticPart, error,
};
use glam::Mat4;
use std::{collections::BTreeMap, rc::Rc, sync::Arc};
use voxy_assets::{ImportInputs, ResourcePackage, SourcePath};
use voxy_model::{
    ImportedGltf, ModelAsset, ModelGeometry, ModelImportConfig, ModelLimits, ModelTexture,
    import_project_gltf,
};
use voxy_render::{
    ObjAsset, ObjLimits, SceneMesh, SceneRenderer, SceneSkinError, SceneSkinner, SceneTexture,
    TextureSampling,
};
use wasm_bindgen::JsValue;

mod lod;
pub(super) use lod::{ProjectLod, select_geometry, select_lod};
mod cpu_morph;
pub(super) use cpu_morph::prepare_cpu_morph;
mod skinned_lod;
pub(super) use skinned_lod::prepare_skinned_lod;
mod store;
pub(super) use store::{ModelStore, SceneModels};

fn decode_gltf(
    package: &ResourcePackage,
    source: &SourcePath,
) -> Result<(Arc<[u8]>, ImportedGltf), JsValue> {
    let mut inputs = ImportInputs::new(34, 32 * 1024 * 1024);
    let mut read = |source: &SourcePath| {
        inputs
            .read(source.observation_id(), |id, limit| {
                package.read(id, limit.min(SOURCE_BYTES))
            })
            .map_err(|failure| format!("{failure:?}"))
    };
    let bytes = read(source).map_err(error)?;
    let imported = import_project_gltf::<Box<dyn std::error::Error>>(&bytes.bytes, |uri| {
        Ok(read(&source.sibling(uri)?)?.bytes.to_vec())
    })
    .map_err(error)?;
    Ok((bytes.bytes, imported))
}

fn parse_animated(bytes: &[u8], buffers: &[Vec<u8>]) -> Result<ModelAsset, JsValue> {
    let buffers: Vec<_> = buffers.iter().map(Vec::as_slice).collect();
    let model = ModelAsset::parse_animated(
        bytes,
        &buffers,
        ModelLimits {
            bytes: 32 * 1024 * 1024,
            vertices: 65_536,
            indices: 196_608,
            keys: 65_536,
        },
    )
    .map_err(error)?;
    if model.primitives.len() > 128 {
        return Err(error("animated primitive budget exceeded"));
    }
    Ok(model)
}

pub(super) fn load_animation_source(
    package: &ResourcePackage,
    source: &SourcePath,
) -> Result<Arc<ModelAsset>, JsValue> {
    let (bytes, imported) = decode_gltf(package, source)?;
    let ImportedGltf::Animated { buffers, .. } = imported else {
        return Err(error("retarget source must contain an animation rig"));
    };
    parse_animated(&bytes, &buffers).map(Arc::new)
}

// Depth precision is optional. It cannot reduce the existing GPU mesh
// allowance or make a formerly valid package fail to load.
#[derive(Clone, Copy)]
struct UploadBudget {
    geometry: u64,
    bounds: u64,
    /// A mesh went without depth bounds because they were used up.
    bounds_skipped: bool,
    /// Estimated CPU memory the models keep: twice their encoded buffers.
    decoded: u64,
}

impl UploadBudget {
    fn new() -> Self {
        Self {
            geometry: GEOMETRY_BYTES,
            bounds: 2 * 1024 * 1024,
            bounds_skipped: false,
            decoded: 0,
        }
    }

    fn charge(&mut self, bytes: u64) -> Result<(), JsValue> {
        self.geometry = self
            .geometry
            .checked_sub(bytes)
            .ok_or_else(|| error("browser project geometry budget exceeded"))?;
        Ok(())
    }

    fn keep_decoded(&mut self, encoded: usize) {
        self.decoded += encoded as u64 * 2;
    }

    fn depth_bounds(&mut self, mesh: &SceneMesh) -> Option<voxy_render::SceneDepthBounds> {
        if self.bounds == 0 {
            self.bounds_skipped = true;
            return None;
        }
        let bounds = voxy_render::SceneDepthBounds::new(mesh);
        let Some(left) = self.bounds.checked_sub(bounds.allocation_bytes()) else {
            self.bounds_skipped = true;
            return None;
        };
        self.bounds = left;
        Some(bounds)
    }
}

fn upload_geometry(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    mesh: &SceneMesh,
    remaining: &mut UploadBudget,
) -> Result<Rc<StaticPart>, JsValue> {
    remaining.charge(SceneRenderer::mesh_allocation_bytes(mesh))?;
    let bounds = remaining.depth_bounds(mesh);
    let geometry = renderer.upload_mesh(device, mesh).map_err(error)?;
    Ok(Rc::new(StaticPart { geometry, bounds }))
}

fn upload_animated(
    model: ModelAsset,
    textures: &mut ProjectTextures<'_>,
    remaining_geometry: &mut UploadBudget,
    skinner: &mut Option<Rc<SceneSkinner>>,
) -> Result<ProjectModel, JsValue> {
    let needs_skinner = model.has_morph()
        || model
            .primitives
            .iter()
            .any(|primitive| matches!(primitive.geometry, ModelGeometry::Skinned(_)));
    let mut cpu_fallback = false;
    if needs_skinner && skinner.is_none() {
        match SceneSkinner::new(textures.renderer) {
            Ok(created) => *skinner = Some(Rc::new(created)),
            Err(SceneSkinError::Unsupported) => {
                // WebGL/no-compute backends bake skinned and morph parts on the CPU.
                cpu_fallback = true;
            }
            Err(failure) => return Err(error(failure)),
        }
    }
    let cpu_morph = cpu_fallback && model.has_morph();
    let mut parts = Vec::with_capacity(model.primitives.len());
    for (index, primitive) in model.primitives.iter().enumerate() {
        let geometry = if cpu_morph {
            PartGeometry::CpuMorph
        } else {
            let morph = model.morph_source(index).map_err(error)?;
            match (&primitive.geometry, morph) {
                (ModelGeometry::Static(mesh), None) => PartGeometry::Static(upload_geometry(
                    textures.renderer,
                    textures.device,
                    mesh,
                    remaining_geometry,
                )?),
                (ModelGeometry::Skinned(mesh), None) if cpu_fallback => PartGeometry::CpuSkin {
                    mesh: Arc::new(mesh.clone()),
                    color: primitive.color,
                },
                (geometry, morph) => {
                    let skinner = skinner
                        .as_ref()
                        .ok_or_else(|| error("scene skinning error: Unsupported"))?;
                    let live = GEOMETRY_BYTES - remaining_geometry.geometry;
                    let source = match (geometry, morph) {
                        (_, Some(morph)) => {
                            skinner.upload_morph_source(Arc::new(morph), live, GEOMETRY_BYTES)
                        }
                        (ModelGeometry::Skinned(mesh), None) => {
                            skinner.upload_source(Arc::new(mesh.clone()), live, GEOMETRY_BYTES)
                        }
                        (ModelGeometry::Static(_), None) => unreachable!(),
                    }
                    .map_err(error)?;
                    remaining_geometry.geometry -= source.allocation_bytes();
                    PartGeometry::Skin {
                        source,
                        color: primitive.color,
                    }
                }
            }
        };
        parts.push(ModelPart {
            matrix: Mat4::IDENTITY,
            geometry,
            texture: textures.binding(&primitive.material, primitive.base_color_texture)?,
        });
    }
    Ok(ProjectModel {
        parts,
        animation: Some(Arc::new(model)),
        lod: None,
        part_lods: BTreeMap::new(),
    })
}

fn node_texture(node: &voxy_model::ImportedNode) -> Option<ModelTexture> {
    node.image.map(|image| ModelTexture {
        image,
        sampling: node.sampling,
        use_mips: node.use_mips,
    })
}

/// Resolves an `editor.model-part.v1` node index against imported glTF nodes.
/// A part must name a mesh-bearing node; non-mesh hierarchy nodes and
/// out-of-range indices reject with the same wording as the native player.
pub(super) fn select_static_node(
    nodes: &[voxy_model::ImportedNode],
    part: u32,
) -> Result<voxy_model::StaticPart<'_>, JsValue> {
    voxy_model::select_static_part(nodes, part).map_err(|failure| error(failure.message(part)))
}

/// A hierarchy/container part selection draws nothing in the browser player;
/// its children carry concrete mesh-part indices.
pub(super) fn empty_part_model() -> ProjectModel {
    ProjectModel {
        parts: Vec::new(),
        animation: None,
        lod: None,
        part_lods: BTreeMap::new(),
    }
}

/// Uploads one selected static glTF/vmodel node as a single base-geometry part.
/// The scene object's own world transform replaces the glTF node's local
/// transform, matching expanded hierarchies in the editor and the native
/// player; selected parts intentionally use base node geometry without LOD.
fn upload_static_node_part(
    node: &voxy_model::ImportedNode,
    sidecar: Option<&ModelImportConfig>,
    images: &[voxy_render::ImageAsset],
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    remaining_geometry: &mut UploadBudget,
) -> Result<ProjectModel, JsValue> {
    let raw_mesh = node
        .mesh
        .as_ref()
        .ok_or_else(|| error("missing model part mesh"))?;
    let mesh = match sidecar {
        Some(cfg) => cfg.static_mesh(raw_mesh).map_err(error)?,
        None => raw_mesh.clone(),
    };
    let geometry = upload_geometry(renderer, device, &mesh, remaining_geometry)?;
    let mut textures = ProjectTextures::new(renderer, device, queue, images, sidecar.copied());
    let texture = textures.binding(&node.material, node_texture(node))?;
    Ok(ProjectModel {
        parts: vec![ModelPart {
            matrix: Mat4::IDENTITY,
            geometry: PartGeometry::Static(geometry),
            texture,
        }],
        animation: None,
        lod: None,
        part_lods: BTreeMap::new(),
    })
}

fn read_sidecar(
    package: &ResourcePackage,
    source: &SourcePath,
) -> Result<Option<ModelImportConfig>, JsValue> {
    let settings = SourcePath::new(format!("{}.import.json", source.as_str())).map_err(error)?;
    package
        .read_optional(&settings.observation_id(), 4096)
        .map_err(error)?
        .map(|bytes| ModelImportConfig::from_json(&bytes))
        .transpose()
        .map_err(|reason| error(format!("model sidecar: {reason}")))
}

#[expect(
    clippy::too_many_lines,
    reason = "static, animated and certified LOD model loading share one bounded entry point"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "package, source path, part selection, renderer/device/queue, budget and skinner are all required"
)]
fn load_model(
    package: &ResourcePackage,
    source: &SourcePath,
    part: Option<u32>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    remaining_geometry: &mut UploadBudget,
    skinner: &mut Option<Rc<SceneSkinner>>,
) -> Result<ProjectModel, JsValue> {
    let extension = std::path::Path::new(source.as_str())
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if extension == "vmodel" {
        return lod::load_vmodel(
            package,
            source,
            part,
            renderer,
            device,
            queue,
            remaining_geometry,
            skinner,
        );
    }
    let sidecar = read_sidecar(package, source)?;
    let upload = |mesh: &SceneMesh, remaining: &mut UploadBudget| {
        upload_geometry(renderer, device, mesh, remaining)
    };
    let upload_static = |mesh: &SceneMesh, remaining: &mut UploadBudget| {
        let Some(cfg) = sidecar.filter(|cfg| cfg.changes_static_mesh()) else {
            return upload(mesh, remaining);
        };
        upload(&cfg.static_mesh(mesh).map_err(error)?, remaining)
    };
    let single =
        |mesh: &SceneMesh, remaining: &mut UploadBudget| -> Result<ProjectModel, JsValue> {
            Ok(ProjectModel {
                parts: vec![ModelPart {
                    matrix: Mat4::IDENTITY,
                    geometry: PartGeometry::Static(upload_static(mesh, remaining)?),
                    texture: None,
                }],
                animation: None,
                lod: None,
                part_lods: BTreeMap::new(),
            })
        };
    if extension == "obj" {
        if part.is_some() {
            return Err(error("model part selection requires a glTF hierarchy"));
        }
        let limits = ObjLimits::default();
        let bytes = package
            .read(&source.observation_id(), limits.source_bytes)
            .map_err(error)?;
        let obj =
            ObjAsset::parse(std::str::from_utf8(&bytes).map_err(error)?, limits).map_err(error)?;
        return single(&obj.mesh, remaining_geometry);
    }
    if extension != "gltf" && extension != "glb" {
        return Err(error(format!(
            "unsupported browser project model: {}",
            source.as_str()
        )));
    }
    let (bytes, imported) = decode_gltf(package, source)?;
    let (nodes, images) = match imported {
        ImportedGltf::Static {
            mesh,
            mut nodes,
            images,
        } => {
            if let Some(part) = part {
                // Apply the base sidecar to node meshes/transforms exactly as a
                // whole static import would before selecting one part.
                if let Some(cfg) = sidecar {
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
            // Play and standalone transform the combined mesh for whole,
            // untextured static models (including inverse-transpose normals).
            if nodes.iter().all(|node| node.image.is_none()) {
                return single(&mesh, remaining_geometry);
            }
            (nodes, images)
        }
        ImportedGltf::Animated { buffers, images } => {
            if part.is_some() {
                return Err(error("animated models require a whole-model owner"));
            }
            let model = parse_animated(&bytes, &buffers)?;
            remaining_geometry
                .keep_decoded(bytes.len() + buffers.iter().map(Vec::len).sum::<usize>());
            let mut textures = ProjectTextures::new(renderer, device, queue, &images, sidecar);
            return upload_animated(model, &mut textures, remaining_geometry, skinner);
        }
    };
    upload_static_gltf_nodes(
        nodes,
        &images,
        sidecar,
        renderer,
        device,
        queue,
        remaining_geometry,
    )
}

/// Groups textured static glTF/GLB nodes into per-node base draws. Used for
/// whole models with mixed/multiple textures (including multi-material
/// certified bases, where a single certified mesh cannot carry all textures).
fn upload_static_gltf_nodes(
    nodes: Vec<voxy_model::ImportedNode>,
    images: &[voxy_render::ImageAsset],
    sidecar: Option<ModelImportConfig>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    remaining_geometry: &mut UploadBudget,
) -> Result<ProjectModel, JsValue> {
    let upload_static = |mesh: &SceneMesh, remaining: &mut UploadBudget| {
        let Some(cfg) = sidecar.filter(|cfg| cfg.changes_static_mesh()) else {
            return upload_geometry(renderer, device, mesh, remaining);
        };
        upload_geometry(
            renderer,
            device,
            &cfg.static_mesh(mesh).map_err(error)?,
            remaining,
        )
    };
    let mut worlds: Vec<Mat4> = Vec::with_capacity(nodes.len());
    let mut parts = Vec::new();
    let mut geometry = BTreeMap::new();
    let mut textures = ProjectTextures::new(renderer, device, queue, images, sidecar);
    for node in nodes {
        let mut local = node.local;
        if let Some(cfg) = sidecar {
            local.translation = cfg.translation(local.translation);
        }
        let local = local.matrix().map_err(error)?;
        let matrix = node.parent.map_or(local, |parent| worlds[parent] * local);
        if !matrix.is_finite() {
            return Err(error("glTF world transform overflow"));
        }
        worlds.push(matrix);
        let Some(mesh) = &node.mesh else { continue };
        let key = node
            .geometry_key
            .ok_or_else(|| error("missing glTF primitive identity"))?;
        let geometry = match geometry.entry(key) {
            std::collections::btree_map::Entry::Occupied(entry) => Rc::clone(entry.get()),
            std::collections::btree_map::Entry::Vacant(entry) => {
                Rc::clone(entry.insert(upload_static(mesh, remaining_geometry)?))
            }
        };
        let texture = textures.binding(&node.material, node_texture(&node))?;
        parts.push(ModelPart {
            matrix,
            geometry: PartGeometry::Static(geometry),
            texture,
        });
    }
    Ok(ProjectModel {
        parts,
        animation: None,
        lod: None,
        part_lods: BTreeMap::new(),
    })
}

struct ProjectTextures<'a> {
    renderer: &'a SceneRenderer,
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    images: &'a [voxy_render::ImageAsset],
    sidecar: Option<ModelImportConfig>,
    storage: BTreeMap<usize, SceneTexture>,
    bindings: Vec<((usize, TextureSampling, bool), Rc<SceneTexture>)>,
}

/// Resolves one texture binding against optional model-wide/per-material sidecar settings.
///
/// Mirrors the editor and native player: a material override replaces each set
/// field over model-wide values, unlisted materials inherit model-wide values and
/// a missing sidecar keeps the glTF-authored sampling.
fn resolved_texture_binding(
    material: &str,
    descriptor: Option<ModelTexture>,
    sidecar: Option<&ModelImportConfig>,
) -> Option<ModelTexture> {
    descriptor.map(|texture| sidecar.map_or(texture, |cfg| cfg.resolve_texture(material, texture)))
}

impl<'a> ProjectTextures<'a> {
    fn new(
        renderer: &'a SceneRenderer,
        device: &'a wgpu::Device,
        queue: &'a wgpu::Queue,
        images: &'a [voxy_render::ImageAsset],
        sidecar: Option<ModelImportConfig>,
    ) -> Self {
        Self {
            renderer,
            device,
            queue,
            images,
            sidecar,
            storage: BTreeMap::new(),
            bindings: Vec::new(),
        }
    }

    fn binding(
        &mut self,
        material: &str,
        descriptor: Option<ModelTexture>,
    ) -> Result<Option<Rc<SceneTexture>>, JsValue> {
        let Some(descriptor) =
            resolved_texture_binding(material, descriptor, self.sidecar.as_ref())
        else {
            return Ok(None);
        };
        let index = descriptor.image;
        let key = (index, descriptor.sampling, descriptor.use_mips);
        if let Some((_, texture)) = self.bindings.iter().find(|(binding, _)| *binding == key) {
            return Ok(Some(Rc::clone(texture)));
        }
        if let std::collections::btree_map::Entry::Vacant(entry) = self.storage.entry(index) {
            let image = self
                .images
                .get(index)
                .ok_or_else(|| error("missing model texture"))?;
            entry.insert(
                self.renderer
                    .upload_image_mips(
                        self.device,
                        self.queue,
                        &image.mip_chain(),
                        TextureSampling::default(),
                    )
                    .map_err(error)?,
            );
        }
        let image = &self.storage[&index];
        let levels = if descriptor.use_mips {
            image.texture().mip_level_count()
        } else {
            1
        };
        let texture = Rc::new(
            self.renderer
                .texture_binding(self.device, image, descriptor.sampling, levels)
                .map_err(error)?,
        );
        self.bindings.push((key, Rc::clone(&texture)));
        Ok(Some(texture))
    }
}
