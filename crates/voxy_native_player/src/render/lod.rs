//! Static model LOD selection, budgeted residency and certified bundle upload
//! for the standalone renderer.

use super::upload::{resolved_static_texture, select_model_part, upload_static_gltf_nodes};
use super::{DrawSlot, ModelKey, StandaloneGraphics, UploadedModel, UploadedPart, ViewSetup};
use crate::loader::lod::{LoadedLodTexture, StaticLodAsset};
use crate::runtime::StandaloneRuntime;
use glam::{Mat4, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxy_render::{
    LodPolicy, SceneCamera, SceneGeometry, SceneLodGeometry, SceneLodHistory, SceneMesh,
    SceneRenderer, SceneTexture, SceneVisibilityMesh,
};
use voxy_scene::NodeId;

pub(super) type LodViewKey = (u8, NodeId);

pub(super) const PRIMARY_VIEW: u8 = 0;
pub(super) const SECONDARY_VIEW: u8 = 1;
pub(super) const MODEL_LOD_POLICY: LodPolicy = LodPolicy {
    target_pixels: 1.0,
    hysteresis: 0.15,
};
pub(super) const DEFAULT_GEOMETRY_BUDGET_BYTES: u64 = 256 * 1024 * 1024;

pub(super) fn lod_views(setup: &ViewSetup) -> Vec<(u8, SceneCamera, [u32; 2])> {
    let mut views = vec![(PRIMARY_VIEW, setup.primary_camera, setup.primary_viewport)];
    if let (Some(camera), Some(viewport)) = (setup.secondary_camera, setup.secondary_viewport_size)
    {
        views.push((SECONDARY_VIEW, camera, viewport));
    }
    views
}

/// Current-frame render worlds for all slots; inactive slots remain `None`.
pub(super) fn scene_worlds(
    runtime: &mut StandaloneRuntime,
    slots: &[DrawSlot],
) -> Result<Vec<Option<Mat4>>, String> {
    let graph = &runtime.project.loaded.graph;
    let mut worlds = Vec::with_capacity(slots.len());
    for slot in slots {
        if !graph
            .active_in_hierarchy(slot.owner)
            .map_err(|error| error.to_string())?
        {
            worlds.push(None);
            continue;
        }
        let world = runtime
            .simulation
            .render_world_cached(graph, &mut runtime.render_worlds, slot.owner)
            .map_err(|error| error.to_string())?;
        worlds.push(Some(world));
    }
    Ok(worlds)
}

#[derive(Debug)]
pub(super) enum UploadedGeometry {
    Single(Arc<SceneGeometry>),
    Lod {
        bundle: SceneLodGeometry,
        min: Vec3,
        max: Vec3,
    },
}

impl UploadedGeometry {
    pub(super) fn is_lod(&self) -> bool {
        matches!(self, Self::Lod { .. })
    }

    pub(super) fn base(&self) -> &SceneGeometry {
        match self {
            Self::Single(geometry) => geometry,
            Self::Lod { bundle, .. } => bundle.level(0).expect("validated LOD base"),
        }
    }

    fn lod_allocation_bytes(&self) -> u64 {
        match self {
            Self::Lod { bundle, .. } => bundle.allocation_bytes(),
            Self::Single(_) => 0,
        }
    }

    fn lod_base_allocation_bytes(&self) -> u64 {
        match self {
            Self::Lod { bundle, .. } => bundle.level(0).map_or(0, SceneGeometry::allocation_bytes),
            Self::Single(_) => 0,
        }
    }

    pub(super) fn desired_for_view(
        &self,
        camera: Option<SceneCamera>,
        world: Mat4,
        viewport: [u32; 2],
        previous: Option<usize>,
    ) -> Option<usize> {
        let Self::Lod { bundle, min, max } = self else {
            return None;
        };
        Some(
            camera
                .and_then(|camera| {
                    camera
                        .lod_bounds(world, *min, *max)
                        .ok()
                        .and_then(|bounds| {
                            bundle
                                .desired_level_for_camera(
                                    camera,
                                    bounds,
                                    viewport,
                                    bundle.model_policy(),
                                    previous,
                                )
                                .ok()
                        })
                })
                .unwrap_or(0),
        )
    }

    pub(super) fn for_view<'g>(
        &'g self,
        camera: Option<SceneCamera>,
        world: Mat4,
        viewport: [u32; 2],
        history: Option<&mut SceneLodHistory>,
    ) -> &'g SceneGeometry {
        if let Self::Lod { bundle, min, max } = self
            && let Some(history) = history
        {
            if let Some(camera) = camera
                && let Ok(bounds) = camera.lod_bounds(world, *min, *max)
                && let Ok((_, geometry)) = bundle.select_with_history(
                    camera,
                    bounds,
                    viewport,
                    bundle.model_policy(),
                    history,
                )
            {
                return geometry;
            }
            history.reset();
        }
        self.base()
    }

    fn evict_unrequested(&mut self, requested: &BTreeSet<usize>) {
        if let Self::Lod { bundle, .. } = self {
            for index in 1..bundle.level_count() {
                if !requested.contains(&index) {
                    let _ = bundle.evict_level(index);
                }
            }
        }
    }

    pub(super) fn ensure_level(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        index: usize,
        budget: u64,
    ) -> Result<bool, String> {
        match self {
            Self::Lod { bundle, .. } => renderer
                .ensure_lod_level(device, bundle, index, budget)
                .map_err(|error| error.to_string()),
            Self::Single(_) => Ok(false),
        }
    }
}

impl UploadedModel {
    pub(super) fn has_lod(&self) -> bool {
        self.parts.iter().any(|part| part.geometry.is_lod())
    }

    fn geometry_bytes(&self) -> u64 {
        let mut seen = BTreeSet::new();
        let mut bytes = 0;
        for part in &self.parts {
            match &part.geometry {
                UploadedGeometry::Single(geometry) => {
                    if seen.insert(Arc::as_ptr(geometry)) {
                        bytes += geometry.allocation_bytes();
                    }
                }
                UploadedGeometry::Lod { bundle, .. } => bytes += bundle.allocation_bytes(),
            }
        }
        bytes
    }

    /// Geometry and textures held while no scene draws this model.
    pub(super) fn resident_bytes(&self) -> u64 {
        let mut seen = BTreeSet::new();
        let textures: u64 = self
            .parts
            .iter()
            .filter_map(|part| part.texture.as_ref())
            .chain(self.animated_textures.iter().flatten())
            .filter(|texture| seen.insert(Arc::as_ptr(texture)))
            .map(|texture| texture.allocation_bytes())
            .sum();
        self.geometry_bytes() + textures
    }

    /// Return to the freshly uploaded state: only the base level is resident.
    pub(super) fn release_lod_levels(&mut self) {
        self.evict_unrequested(&BTreeSet::new());
    }

    fn bundle_allocation_bytes(&self) -> u64 {
        self.parts
            .iter()
            .map(|part| part.geometry.lod_allocation_bytes())
            .sum()
    }

    fn base_allocation_bytes(&self) -> u64 {
        self.parts
            .iter()
            .map(|part| part.geometry.lod_base_allocation_bytes())
            .sum()
    }

    fn evict_unrequested(&mut self, requested: &BTreeSet<usize>) {
        for part in &mut self.parts {
            part.geometry.evict_unrequested(requested);
        }
    }

    fn ensure_lod_level(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        index: usize,
        budget: u64,
    ) -> Result<bool, String> {
        let mut loaded = false;
        for part in &mut self.parts {
            loaded |= part
                .geometry
                .ensure_level(renderer, device, index, budget)?;
        }
        Ok(loaded)
    }
}

impl StandaloneGraphics {
    pub(super) fn reconcile_lod(
        &mut self,
        device: &wgpu::Device,
        worlds: &[Option<Mat4>],
        views: &[(u8, SceneCamera, [u32; 2])],
    ) -> Result<(), String> {
        // Keep ordinary OBJ/glTF/animated frames on their existing path: no
        // extra world-cache queries, history bookkeeping or residency work.
        if !self.models.values().any(UploadedModel::has_lod) {
            return Ok(());
        }
        if !views.iter().any(|(view, _, _)| *view == SECONDARY_VIEW) {
            self.lod_history
                .retain(|(view, _), _| *view == PRIMARY_VIEW);
        }
        let mut requested = BTreeMap::<ModelKey, BTreeSet<usize>>::new();
        for (slot_index, slot) in self.slots.iter().enumerate() {
            let Some(node_world) = worlds.get(slot_index).copied().flatten() else {
                continue;
            };
            let Some(model) = self.models.get(&slot.asset) else {
                continue;
            };
            for &(view, camera, viewport) in views {
                let previous = self
                    .lod_history
                    .get(&(view, slot.owner))
                    .and_then(SceneLodHistory::previous);
                for part in &model.parts {
                    let world = node_world * part.local;
                    if let Some(level) =
                        part.geometry
                            .desired_for_view(Some(camera), world, viewport, previous)
                    {
                        requested
                            .entry(slot.asset.clone())
                            .or_default()
                            .insert(level);
                    }
                }
            }
        }
        let budget = self
            .geometry_budget
            .unwrap_or(DEFAULT_GEOMETRY_BUDGET_BYTES);
        let _ = reconcile_lod_residency(
            &self.renderer,
            device,
            &mut self.models,
            &requested,
            0,
            budget,
        );
        Ok(())
    }
}

pub(super) fn configured_geometry_budget() -> Result<u64, String> {
    std::env::var("VOXY_GPU_GEOMETRY_BUDGET_BYTES").map_or(
        Ok(DEFAULT_GEOMETRY_BUDGET_BYTES),
        |value| {
            value
                .parse::<u64>()
                .map_err(|error| format!("VOXY_GPU_GEOMETRY_BUDGET_BYTES: {error}"))
        },
    )
}

/// Admits optional LOD levels across all views from one global model-geometry
/// budget. Base geometry is mandatory; unrequested optional levels are evicted
/// before admission so budget pressure cannot leak old index buffers.
pub(super) fn reconcile_lod_residency(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    models: &mut BTreeMap<ModelKey, UploadedModel>,
    requested: &BTreeMap<ModelKey, BTreeSet<usize>>,
    other_bytes: u64,
    budget: u64,
) -> (u64, BTreeSet<(ModelKey, usize)>) {
    let mandatory = other_bytes
        + models
            .values()
            .map(|model| {
                model
                    .geometry_bytes()
                    .saturating_sub(model.bundle_allocation_bytes())
                    .saturating_add(model.base_allocation_bytes())
            })
            .sum::<u64>();
    let mut candidates = Vec::new();
    for (asset, levels) in requested {
        let Some(model) = models.get(asset) else {
            continue;
        };
        for part in &model.parts {
            let UploadedGeometry::Lod { bundle, .. } = &part.geometry else {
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
                candidates.push((
                    round,
                    asset.clone(),
                    level,
                    bytes,
                    saved,
                    bundle.level(level).is_some(),
                ));
            }
        }
    }
    candidates.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| {
                (u128::from(right.4) * u128::from(left.3))
                    .cmp(&(u128::from(left.4) * u128::from(right.3)))
            })
            .then_with(|| right.5.cmp(&left.5))
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| right.2.cmp(&left.2))
    });
    let mut available = budget.saturating_sub(mandatory);
    let mut admitted = BTreeMap::<ModelKey, BTreeSet<usize>>::new();
    let mut pending = BTreeSet::new();
    for (_, asset, level, bytes, _, _) in candidates {
        if bytes <= available {
            available -= bytes;
            admitted.entry(asset).or_default().insert(level);
        } else {
            pending.insert((asset, level));
        }
    }
    let empty = BTreeSet::new();
    for (asset, model) in models.iter_mut() {
        model.evict_unrequested(admitted.get(asset).unwrap_or(&empty));
    }
    let mut live = other_bytes
        + models
            .values()
            .map(UploadedModel::geometry_bytes)
            .sum::<u64>();
    for (asset, levels) in &admitted {
        let Some(model) = models.get_mut(asset) else {
            continue;
        };
        for &level in levels {
            let before = model.geometry_bytes();
            let bundle_before = model.bundle_allocation_bytes();
            let available = budget.saturating_sub(live.saturating_sub(bundle_before));
            if model
                .ensure_lod_level(renderer, device, level, available)
                .is_err()
            {
                pending.insert((asset.clone(), level));
            }
            live = live.saturating_add(model.geometry_bytes().saturating_sub(before));
        }
    }
    (live, pending)
}

/// Upload exact geometry unless the process explicitly enables generated LODs.
/// A small or ineligible mesh keeps its ordinary single-geometry allocation.
pub(super) fn upload_geometry(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    mesh: &SceneMesh,
    automatic: bool,
) -> Result<UploadedGeometry, String> {
    if automatic
        && LodPolicy::automatic().is_some()
        && let Some(bundle) = renderer
            .upload_streaming_auto_lod_mesh(device, mesh)
            .map_err(|error| error.to_string())?
    {
        let (min, max) = mesh_bounds(mesh);
        return Ok(UploadedGeometry::Lod { bundle, min, max });
    }
    renderer
        .upload_mesh(device, mesh)
        .map(|geometry| UploadedGeometry::Single(Arc::new(geometry)))
        .map_err(|error| error.to_string())
}

pub(super) fn mesh_bounds(mesh: &SceneMesh) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for vertex in mesh.vertices() {
        let position = Vec3::from_array(vertex.position);
        min = min.min(position);
        max = max.max(position);
    }
    (min, max)
}

fn upload_lod_texture(
    texture: &LoadedLodTexture,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<Arc<SceneTexture>, String> {
    let uploaded = if texture.use_mips {
        renderer.upload_image_mips(device, queue, &texture.image.mip_chain(), texture.sampling)
    } else {
        renderer.upload_image(device, queue, &texture.image, texture.sampling)
    }
    .map_err(|error| error.to_string())?;
    Ok(Arc::new(uploaded))
}

fn upload_node_texture(
    node: &voxy_model::ImportedNode,
    images: &[voxy_render::ImageAsset],
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<Option<Arc<SceneTexture>>, String> {
    let Some(image) = node.image else {
        return Ok(None);
    };
    let Some(image) = images.get(image) else {
        return Ok(None);
    };
    let uploaded = if node.use_mips {
        renderer.upload_image_mips(device, queue, &image.mip_chain(), node.sampling)
    } else {
        renderer.upload_image(device, queue, image, node.sampling)
    }
    .map_err(|error| error.to_string())?;
    Ok(Some(Arc::new(uploaded)))
}

/// Uploads the certified combined base as a streaming LOD bundle with its
/// whole-model texture binding. A concrete `editor.model-part.v1` selection
/// uses its per-part certificate and node texture when present, otherwise the
/// existing base-node fallback; both keep the node's base material binding.
pub(super) fn upload_static_lod(
    asset: &StaticLodAsset,
    selected: Option<u32>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    if let Some(index) = selected {
        if !asset.from_gltf {
            return Err("model part selection requires a glTF hierarchy".into());
        }
        let mut nodes = asset.nodes.clone();
        let mut node = select_model_part(&mut nodes, index)?.clone();
        if let Some(artifact) = asset.part_lods.get(&index)
            && let Some(mesh) = node.mesh.as_ref()
        {
            let bundle = renderer
                .upload_streaming_certified_lod_mesh(device, mesh, Arc::clone(artifact))
                .map_err(|error| error.to_string())?;
            let (min, max) = mesh_bounds(mesh);
            let texture = if let Some(texture) = asset.part_textures.get(&index) {
                Some(upload_lod_texture(texture, renderer, device, queue)?)
            } else {
                upload_node_texture(&node, &asset.images, renderer, device, queue)?
            };
            return Ok(UploadedModel {
                parts: vec![UploadedPart {
                    local: Mat4::IDENTITY,
                    geometry: UploadedGeometry::Lod { bundle, min, max },
                    visibility: SceneVisibilityMesh::new(mesh),
                    texture,
                }],
                animated: None,
                animated_textures: Vec::new(),
                skinned_lod: None,
            });
        }
        if let Some((_, sampling, use_mips)) =
            resolved_static_texture(&node, asset.sidecar.as_deref())
        {
            // A `.vmodel` sidecar cannot change certified base geometry; the
            // editor only carries per-material texture sampling onto its nodes.
            node.sampling = sampling;
            node.use_mips = use_mips;
        }
        return upload_static_gltf_nodes(
            std::slice::from_ref(&node),
            &asset.images,
            None,
            renderer,
            device,
            queue,
        );
    }
    if asset.multi_material {
        // Multiple base materials cannot share one certified mesh draw; keep
        // per-node grouped base draws with their textures (bounded LOD0
        // fallback, matching web and editor).
        return upload_static_gltf_nodes(
            &asset.nodes,
            &asset.images,
            asset.sidecar.as_deref().copied(),
            renderer,
            device,
            queue,
        );
    }
    let bundle = renderer
        .upload_streaming_certified_lod_mesh(device, &asset.mesh, Arc::clone(&asset.artifact))
        .map_err(|error| error.to_string())?;
    let (min, max) = mesh_bounds(&asset.mesh);
    let texture = asset
        .texture
        .as_ref()
        .map(|texture| upload_lod_texture(texture, renderer, device, queue))
        .transpose()?;
    Ok(UploadedModel {
        parts: vec![UploadedPart {
            local: Mat4::IDENTITY,
            geometry: UploadedGeometry::Lod { bundle, min, max },
            visibility: SceneVisibilityMesh::new(&asset.mesh),
            texture,
        }],
        animated: None,
        animated_textures: Vec::new(),
        skinned_lod: None,
    })
}
