//! One GPU publication per immutable model revision, shared across its scene owners.
use crate::{
    ModelGraphics, PartGraphics, PartLodGraphics, WholePartGraphics, import::EditorAsset,
    selection_outline,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Weak},
};
use voxy_render::{SceneError, SceneGeometry, SceneRenderer, SceneTexture, TextureSampling};

fn mesh_bounds(mesh: &voxy_render::SceneMesh) -> (glam::Vec3, glam::Vec3) {
    let mut min = glam::Vec3::splat(f32::INFINITY);
    let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
    for vertex in mesh.vertices() {
        let position = glam::Vec3::from_array(vertex.position);
        min = min.min(position);
        max = max.max(position);
    }
    (min, max)
}
#[derive(Debug)]
pub(crate) struct GeometryBudgetExceeded {
    pub(crate) additional: u64,
    live: u64,
    limit: u64,
}
impl std::fmt::Display for GeometryBudgetExceeded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "GPU geometry budget exceeded: live={} additional={} limit={}",
            self.live, self.additional, self.limit
        )
    }
}
impl std::error::Error for GeometryBudgetExceeded {}

/// Weak references do not retain images after their last model revision is gone.
#[derive(Debug)]
pub(super) struct ResidencyCache {
    identity: Arc<()>,
    ui_origin: Option<Arc<()>>,
    images: BTreeMap<[u8; 32], (Weak<SceneTexture>, u64)>,
    pub(super) budget: u64,
    epoch: u64,
    pub(super) geometry_live: u64,
    pub(super) geometry_budget: u64,
}
impl Default for ResidencyCache {
    fn default() -> Self {
        Self::with_budget(256 * 1024 * 1024)
    }
}
impl ResidencyCache {
    /// Private transaction index. Weak entries preserve sharing and live-byte
    /// admission without retaining or mutating the original publication.
    pub(super) fn fork_for_upload(&self) -> Self {
        let Self {
            images,
            identity: _,
            ui_origin: _,
            budget,
            epoch,
            geometry_live,
            geometry_budget,
        } = self;
        Self {
            identity: Arc::new(()),
            ui_origin: None,
            images: images.clone(),
            budget: *budget,
            epoch: *epoch,
            geometry_live: *geometry_live,
            geometry_budget: *geometry_budget,
        }
    }
    // Only a UI transaction preserves the destination for a staged model.
    // Normal cache replacements still invalidate every outstanding upload.
    pub(super) fn fork_for_ui(&self) -> Self {
        let mut cache = self.fork_for_upload();
        cache.ui_origin = Some(self.model_destination().clone());
        cache
    }

    pub(super) fn model_destination(&self) -> &Arc<()> {
        self.ui_origin.as_ref().unwrap_or(&self.identity)
    }

    // Mutates the private candidate only. Count both old and new geometry
    // until the exclusive swap and keep every still-live UI texture indexed.
    pub(super) fn admit_concurrent_draws(
        &mut self,
        live: &Self,
        geometry: u64,
        replaced: u64,
        added: u64,
    ) -> bool {
        if self.budget != live.budget
            || self.geometry_budget != live.geometry_budget
            || geometry < replaced
            || geometry
                .checked_add(added)
                .is_none_or(|peak| peak > live.geometry_budget)
        {
            return false;
        }
        self.prune();
        for (&key, (texture, bytes)) in &live.images {
            if texture.strong_count() == 0 {
                continue;
            }
            // Two independent uploads of identical bytes cannot share a
            // single weak entry. Restage against the current index instead.
            if let Some((other, _)) = self.images.get(&key) {
                if !texture.ptr_eq(other) {
                    return false;
                }
            } else {
                self.images.insert(key, (texture.clone(), *bytes));
            }
        }
        if self.live_bytes() > live.budget {
            return false;
        }
        self.epoch = live.epoch.wrapping_add(1);
        self.geometry_live = geometry - replaced + added;
        true
    }

    pub(super) fn with_budget(budget: u64) -> Self {
        Self {
            identity: Arc::new(()),
            ui_origin: None,
            images: BTreeMap::new(),
            budget,
            epoch: 0,
            geometry_live: 0,
            geometry_budget: 256 * 1024 * 1024,
        }
    }
    pub(super) fn identity(&self) -> Arc<()> {
        self.identity.clone()
    }
    pub(super) fn state(&self) -> (u64, u64, u64, u64) {
        (
            self.epoch,
            self.budget,
            self.geometry_live,
            self.geometry_budget,
        )
    }
    pub(super) fn live_bytes(&self) -> u64 {
        self.images
            .values()
            .filter(|(image, _)| image.strong_count() > 0)
            .map(|(_, bytes)| bytes)
            .sum()
    }
    fn admit(&self, additional: u64) -> Result<(), Box<dyn std::error::Error>> {
        let live = self.live_bytes();
        if additional > self.budget.saturating_sub(live) {
            return Err(format!(
                "GPU image budget exceeded: live={live} additional={additional} limit={}",
                self.budget
            )
            .into());
        }
        Ok(())
    }
    fn preflight(&mut self, asset: &EditorAsset) -> Result<(), Box<dyn std::error::Error>> {
        self.prune();
        let mut incoming = BTreeMap::new();
        let indices: std::collections::BTreeSet<_> = asset
            .nodes
            .iter()
            .filter_map(|node| node.image)
            .chain(asset.animated.iter().flat_map(|model| {
                model
                    .primitives
                    .iter()
                    .filter_map(|p| p.base_color_texture.map(|t| t.image))
            }))
            .collect();
        for index in indices {
            let image = asset.images.get(index).ok_or(SceneError::InvalidTexture)?;
            let key = image_key(image);
            if !self.images.contains_key(&key) {
                incoming.insert(key, mip_bytes(image.width(), image.height()));
            }
        }
        self.admit(incoming.values().sum())
    }

    pub(super) fn preflight_images(
        &mut self,
        images: &[voxy_render::ImageAsset],
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.prune();
        let incoming: BTreeMap<_, _> = images
            .iter()
            .filter_map(|image| {
                let key = image_key(image);
                (!self.images.contains_key(&key))
                    .then_some((key, mip_bytes(image.width(), image.height())))
            })
            .collect();
        self.admit(incoming.values().sum())
    }
    pub(super) fn prune(&mut self) {
        let before = self.images.len();
        self.images.retain(|_, (image, _)| image.strong_count() > 0);
        if before != self.images.len() {
            self.epoch = self.epoch.wrapping_add(1);
        }
    }
    pub(super) fn get_or_upload_on(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &voxy_render::ImageAsset,
    ) -> Result<Arc<SceneTexture>, SceneError> {
        self.prune();
        let key = image_key(image);
        if let Some(image) = self
            .images
            .get(&key)
            .and_then(|(image, _)| Weak::upgrade(image))
        {
            return Ok(image);
        }
        // Full storage lets later base-only and mip-filtered resources share it.
        let texture = Arc::new(renderer.upload_image_mips(
            device,
            queue,
            &image.mip_chain(),
            TextureSampling::default(),
        )?);
        self.images.insert(
            key,
            (
                Arc::downgrade(&texture),
                mip_bytes(image.width(), image.height()),
            ),
        );
        self.epoch = self.epoch.wrapping_add(1);
        Ok(texture)
    }
}
#[derive(Debug)]
pub(super) struct DeferredUpload {
    pub(super) message: String,
    source: Weak<voxy_assets::ImportedAsset<EditorAsset>>,
    state: (u64, u64, u64, u64),
    cache_identity: Weak<()>,
}
impl DeferredUpload {
    pub(super) fn new(
        source: &Arc<voxy_assets::ImportedAsset<EditorAsset>>,
        cache: &ResidencyCache,
        message: String,
    ) -> Self {
        Self {
            message,
            source: Arc::downgrade(source),
            state: cache.state(),
            cache_identity: Arc::downgrade(&cache.identity),
        }
    }
    pub(super) fn blocks(
        &self,
        source: &Arc<voxy_assets::ImportedAsset<EditorAsset>>,
        cache: &ResidencyCache,
    ) -> bool {
        self.state == cache.state()
            && Weak::ptr_eq(&self.cache_identity, &Arc::downgrade(&cache.identity))
            && Weak::ptr_eq(&self.source, &Arc::downgrade(source))
    }
}
fn mip_bytes(mut width: u32, mut height: u32) -> u64 {
    let mut bytes = 0;
    loop {
        bytes += u64::from(width) * u64::from(height) * 4;
        if width == 1 && height == 1 {
            return bytes;
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
}
fn image_key(image: &voxy_render::ImageAsset) -> [u8; 32] {
    let mut hash = blake3::Hasher::new_derive_key("voxy.editor.gpu.rgba8-srgb-mips.v1");
    hash.update(&image.width().to_le_bytes());
    hash.update(&image.height().to_le_bytes());
    hash.update(image.rgba());
    *hash.finalize().as_bytes()
}
/// A model owns either a single geometry or one immutable shared-stream LOD bundle.
#[derive(Debug)]
pub(super) enum ModelGeometry {
    Single(SceneGeometry),
    Lod {
        bundle: voxy_render::SceneLodGeometry,
        min: glam::Vec3,
        max: glam::Vec3,
    },
}
impl ModelGeometry {
    fn upload(
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        asset: &EditorAsset,
    ) -> Result<Self, SceneError> {
        Ok(if let Some(certificate) = &asset.lod {
            let bundle = renderer.upload_streaming_certified_lod_mesh(
                device,
                &asset.mesh,
                Arc::clone(certificate),
            )?;
            let mut min = glam::Vec3::splat(f32::INFINITY);
            let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
            for vertex in asset.mesh.vertices() {
                let position = glam::Vec3::from_array(vertex.position);
                min = min.min(position);
                max = max.max(position);
            }
            ModelGeometry::Lod { bundle, min, max }
        } else {
            ModelGeometry::Single(renderer.upload_mesh(device, &asset.mesh)?)
        })
    }
    pub(super) fn base(&self) -> &SceneGeometry {
        match self {
            Self::Single(geometry) => geometry,
            Self::Lod { bundle, .. } => bundle.level(0).expect("validated LOD base"),
        }
    }
    pub(super) fn desired_for_view(
        &self,
        camera: Option<voxy_render::SceneCamera>,
        world: glam::Mat4,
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
                                    voxy_render::LodPolicy {
                                        target_pixels: 1.0,
                                        hysteresis: 0.15,
                                    },
                                    previous,
                                )
                                .ok()
                        })
                })
                .unwrap_or(0),
        )
    }
    pub(super) fn evict_unrequested(&mut self, requested: &std::collections::BTreeSet<usize>) {
        if let Self::Lod { bundle, .. } = self {
            // Editor imports currently publish at most 16 certified levels.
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
    ) -> Result<bool, SceneError> {
        match self {
            Self::Lod { bundle, .. } => renderer.ensure_lod_level(device, bundle, index, budget),
            Self::Single(_) => Ok(false),
        }
    }
    pub(super) fn allocation_bytes(&self) -> u64 {
        match self {
            Self::Single(geometry) => geometry.allocation_bytes(),
            Self::Lod { bundle, .. } => bundle.allocation_bytes(),
        }
    }
    pub(super) fn for_view(
        &self,
        camera: Option<voxy_render::SceneCamera>,
        world: glam::Mat4,
        viewport: [u32; 2],
        history: &mut voxy_render::SceneLodHistory,
    ) -> &SceneGeometry {
        if let (Self::Lod { bundle, min, max }, Some(camera)) = (self, camera)
            && let Ok(bounds) = camera.lod_bounds(world, *min, *max)
            && let Ok((_, geometry)) = bundle.select_with_history(
                camera,
                bounds,
                viewport,
                voxy_render::LodPolicy {
                    target_pixels: 1.0,
                    hysteresis: 0.15,
                },
                history,
            )
        {
            return geometry;
        }
        history.reset();
        self.base()
    }
}
type SharedGeometry = (Arc<SceneGeometry>, Option<Arc<SceneGeometry>>);
struct CachedTexture {
    image: usize,
    sampling: TextureSampling,
    mips: bool,
    texture: Arc<SceneTexture>,
}
#[expect(
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn model_texture(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    asset: &EditorAsset,
    image_index_option: Option<usize>,
    sampling: TextureSampling,
    use_mips: bool,
    residency_cache: &mut ResidencyCache,
    textures: &mut Vec<CachedTexture>,
    images: &mut BTreeMap<usize, Arc<SceneTexture>>,
) -> Result<Option<Arc<SceneTexture>>, Box<dyn std::error::Error>> {
    let texture = if let Some(image_index) = image_index_option {
        if let Some(cached) = textures.iter().find(|entry| {
            entry.image == image_index && entry.sampling == sampling && entry.mips == use_mips
        }) {
            Some(Arc::clone(&cached.texture))
        } else {
            if let std::collections::btree_map::Entry::Vacant(entry) = images.entry(image_index) {
                let image = asset
                    .images
                    .get(image_index)
                    .ok_or(SceneError::InvalidTexture)?;
                let storage = residency_cache.get_or_upload_on(renderer, device, queue, image)?;
                entry.insert(storage);
            }
            let image = &images[&image_index];
            let levels = if use_mips {
                image.texture().mip_level_count()
            } else {
                1
            };
            let texture = renderer.texture_binding(device, image, sampling, levels)?;
            let texture = Arc::new(texture);
            textures.push(CachedTexture {
                image: image_index,
                sampling,
                mips: use_mips,
                texture: Arc::clone(&texture),
            });
            Some(texture)
        }
    } else {
        None
    };
    Ok(texture)
}

#[derive(Clone)]
pub(crate) struct AnimatedMaterials {
    pub textures: Vec<Option<Arc<SceneTexture>>>,
    pub storage: Vec<Arc<SceneTexture>>,
}
/// Uses the same native texture storage/binding path as normal model uploads.
pub(crate) fn upload_animated_materials(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    asset: &EditorAsset,
    cache: &mut ResidencyCache,
) -> Result<AnimatedMaterials, Box<dyn std::error::Error>> {
    cache.prune();
    let model = asset
        .animated
        .as_ref()
        .ok_or("missing animated material source")?;
    let mut incoming = BTreeMap::new();
    for primitive in &model.primitives {
        if let Some(texture) = primitive.base_color_texture {
            let image = asset
                .images
                .get(texture.image)
                .ok_or(SceneError::InvalidTexture)?;
            let key = image_key(image);
            if !cache.images.contains_key(&key) {
                incoming.insert(key, mip_bytes(image.width(), image.height()));
            }
        }
    }
    cache.admit(incoming.values().sum())?;
    let mut bindings = Vec::new();
    let mut images = BTreeMap::new();
    let mut textures = Vec::new();
    for primitive in &model.primitives {
        let texture = primitive.base_color_texture;
        textures.push(model_texture(
            renderer,
            device,
            queue,
            asset,
            texture.map(|t| t.image),
            texture.map_or_else(TextureSampling::default, |t| t.sampling),
            texture.is_some_and(|t| t.use_mips),
            cache,
            &mut bindings,
            &mut images,
        )?);
    }
    Ok(AnimatedMaterials {
        textures,
        storage: images.into_values().collect(),
    })
}
impl ModelGraphics {
    pub(super) fn geometry_residency_valid(&self, asset: &EditorAsset) -> bool {
        let minimum = Self::geometry_estimate(asset);
        let optional = match (&self.geometry, &asset.lod) {
            (ModelGeometry::Lod { bundle, .. }, Some(source)) => source
                .indices()
                .levels()
                .iter()
                .enumerate()
                .skip(1)
                .filter(|(index, _)| bundle.level(*index).is_some())
                .map(|(_, level)| u64::from(level.index_count) * 4)
                .sum(),
            _ => 0,
        };
        self.geometry_bytes() == minimum.saturating_add(optional)
    }
    fn preview_meshes(
        asset: &EditorAsset,
    ) -> Result<Vec<voxy_render::SceneMesh>, voxy_model::ModelError> {
        match &asset.animated {
            Some(model) if model.primitives.len() > 1 => {
                model.scene_meshes_frame(&model.bind_frame()?)
            }
            _ => Ok(Vec::new()),
        }
    }
    pub(super) fn geometry_estimate(asset: &EditorAsset) -> u64 {
        Self::preview_meshes(asset).map_or(u64::MAX, |preview| {
            Self::geometry_estimate_with_preview(asset, &preview)
        })
    }
    fn geometry_estimate_with_preview(
        asset: &EditorAsset,
        preview: &[voxy_render::SceneMesh],
    ) -> u64 {
        let bytes = |mesh: &voxy_render::SceneMesh| {
            SceneRenderer::mesh_allocation_bytes(mesh)
                + selection_outline(mesh)
                    .ok()
                    .as_ref()
                    .map_or(0, SceneRenderer::mesh_allocation_bytes)
        };
        let mut total = asset.lod.as_ref().map_or_else(
            || bytes(&asset.mesh),
            |certificate| {
                SceneRenderer::certified_lod_mesh_allocation_bytes(&asset.mesh, certificate)
                    .map_or(u64::MAX, |_| {
                        SceneRenderer::mesh_allocation_bytes(&asset.mesh)
                    })
                    .saturating_add(
                        selection_outline(&asset.mesh)
                            .ok()
                            .as_ref()
                            .map_or(0, SceneRenderer::mesh_allocation_bytes),
                    )
            },
        );
        let mut seen = std::collections::BTreeSet::new();
        for node in &asset.nodes {
            if let Some(mesh) = &node.mesh
                && seen.insert(node.geometry_key)
            {
                total += bytes(mesh);
            }
        }
        for mesh in preview {
            total = total.saturating_add(SceneRenderer::mesh_allocation_bytes(mesh));
        }
        for (node, archive) in &asset.part_lods {
            if let Some(mesh) = asset
                .nodes
                .get(*node as usize)
                .and_then(|node| node.mesh.as_ref())
            {
                total = total.saturating_add(
                    SceneRenderer::certified_lod_mesh_allocation_bytes(mesh, archive)
                        .unwrap_or(u64::MAX),
                );
            }
        }
        total
    }

    /// Counts shared primitive/outline allocations once, plus fallback geometry.
    pub(super) fn geometry_bytes(&self) -> u64 {
        let mut bytes = self.geometry.allocation_bytes()
            + self
                .outline
                .as_ref()
                .map_or(0, SceneGeometry::allocation_bytes);
        let mut seen = std::collections::BTreeSet::new();
        for part in self.parts.values() {
            for geometry in std::iter::once(&part.geometry).chain(part.outline.iter()) {
                if seen.insert(Arc::as_ptr(geometry)) {
                    bytes += geometry.allocation_bytes();
                }
            }
        }
        bytes += self
            .part_lods
            .values()
            .map(|part| part.bundle.allocation_bytes())
            .sum::<u64>();
        bytes
            + self
                .animated_preview
                .iter()
                .map(SceneGeometry::allocation_bytes)
                .sum::<u64>()
    }
    #[expect(
        clippy::too_many_lines,
        reason = "one transactional model upload stages textures, whole parts and certified LODs"
    )]
    pub(super) fn upload_on(
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        asset: &EditorAsset,
        residency_cache: &mut ResidencyCache,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let preview = Self::preview_meshes(asset)?;
        let additional = Self::geometry_estimate_with_preview(asset, &preview);
        if additional
            > residency_cache
                .geometry_budget
                .saturating_sub(residency_cache.geometry_live)
        {
            return Err(GeometryBudgetExceeded {
                live: residency_cache.geometry_live,
                additional,
                limit: residency_cache.geometry_budget,
            }
            .into());
        }
        residency_cache.preflight(asset)?;
        let geometry = ModelGeometry::upload(renderer, device, asset)?;
        let outline = selection_outline(&asset.mesh)
            .ok()
            .map(|mesh| renderer.upload_mesh(device, &mesh))
            .transpose()?;
        let mut parts = BTreeMap::new();
        let mut geometry_cache: BTreeMap<(usize, usize), SharedGeometry> = BTreeMap::new();
        let mut textures: Vec<CachedTexture> = Vec::new();
        let mut images: BTreeMap<usize, Arc<SceneTexture>> = BTreeMap::new();
        for (index, node) in asset.nodes.iter().enumerate() {
            let Some(mesh) = &node.mesh else {
                continue;
            };
            let key = node.geometry_key.ok_or(SceneError::InvalidGeometry)?;
            let (geometry, outline) = if let Some(geometry) = geometry_cache.get(&key) {
                geometry.clone()
            } else {
                let geometry = Arc::new(renderer.upload_mesh(device, mesh)?);
                let outline = selection_outline(mesh)
                    .ok()
                    .map(|mesh| renderer.upload_mesh(device, &mesh).map(Arc::new))
                    .transpose()?;
                geometry_cache.insert(key, (Arc::clone(&geometry), outline.clone()));
                (geometry, outline)
            };
            let binding = asset
                .part_textures
                .get(&u32::try_from(index).map_err(|_| SceneError::GeometryCapacityExceeded)?);
            let (image, sampling, use_mips) = binding
                .map_or((node.image, node.sampling, node.use_mips), |binding| {
                    (Some(binding.image), binding.sampling, binding.use_mips)
                });
            let texture = model_texture(
                renderer,
                device,
                queue,
                asset,
                image,
                sampling,
                use_mips,
                residency_cache,
                &mut textures,
                &mut images,
            )?;
            parts.insert(
                u32::try_from(index).map_err(|_| SceneError::GeometryCapacityExceeded)?,
                PartGraphics {
                    geometry,
                    outline,
                    texture,
                },
            );
        }
        // Raw static glTF/GLB whole models with any texture use per-node draws
        // (grouped by node/material) so every material keeps its texture; the
        // combined untextured mesh remains the single-draw fast path.
        let mut whole_parts = Vec::new();
        // Raw textured static models and multi-material certified bases (one
        // certified mesh cannot carry multiple textures) use grouped per-node
        // base draws; single/whole texture bindings keep the LOD path.
        if (asset.lod.is_none()
            || (asset.texture.is_none()
                && asset
                    .nodes
                    .iter()
                    .any(|node| node.mesh.is_some() && node.image.is_some())))
            && asset.animated.is_none()
            && asset
                .nodes
                .iter()
                .any(|node| node.mesh.is_some() && node.image.is_some())
        {
            let mut worlds = Vec::with_capacity(asset.nodes.len());
            for (index, node) in asset.nodes.iter().enumerate() {
                let local = node
                    .local
                    .matrix()
                    .map_err(|_| SceneError::InvalidGeometry)?;
                let world = node.parent.map_or(local, |parent| {
                    worlds.get(parent).copied().unwrap_or(glam::Mat4::IDENTITY) * local
                });
                worlds.push(world);
                if node.mesh.is_some() {
                    whole_parts.push(WholePartGraphics {
                        node: u32::try_from(index)
                            .map_err(|_| SceneError::GeometryCapacityExceeded)?,
                        local: world,
                    });
                }
            }
        }
        let whole_texture = match asset.texture {
            Some(binding) => model_texture(
                renderer,
                device,
                queue,
                asset,
                Some(binding.image),
                binding.sampling,
                binding.use_mips,
                residency_cache,
                &mut textures,
                &mut images,
            )?,
            None => None,
        };
        let mut part_lods = BTreeMap::new();
        for (&node_index, archive) in &asset.part_lods {
            let mesh = asset
                .nodes
                .get(node_index as usize)
                .and_then(|node| node.mesh.as_ref())
                .ok_or(SceneError::InvalidGeometry)?;
            let bundle = renderer.upload_certified_lod_mesh(device, mesh, archive)?;
            let (min, max) = mesh_bounds(mesh);
            part_lods.insert(node_index, PartLodGraphics { bundle, min, max });
        }
        let mut animated_textures = Vec::new();
        if let Some(model) = &asset.animated {
            for primitive in &model.primitives {
                let texture = primitive.base_color_texture;
                animated_textures.push(model_texture(
                    renderer,
                    device,
                    queue,
                    asset,
                    texture.map(|t| t.image),
                    texture.map_or_else(TextureSampling::default, |t| t.sampling),
                    texture.is_some_and(|t| t.use_mips),
                    residency_cache,
                    &mut textures,
                    &mut images,
                )?);
            }
        }
        let animated_preview = preview
            .iter()
            .map(|mesh| renderer.upload_mesh(device, mesh))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            geometry,
            outline,
            parts,
            whole_texture,
            whole_parts,
            part_lods,
            animated_preview,
            animated_textures,
            animated_model: asset.animated.clone(),
            animated_lod: asset.skinned_lod.clone(),
            _images: images.into_values().collect(),
            publication: None,
        })
    }
}

/// One instance in one view. The caller supplies that view's own history;
/// gathering never mutates residency or publishes selection history.
pub(super) struct LodViewRequest<'a> {
    pub asset: &'a voxy_assets::AssetId,
    pub camera: Option<voxy_render::SceneCamera>,
    pub world: glam::Mat4,
    pub viewport: [u32; 2],
    pub previous: Option<usize>,
}
/// Union all views before the exclusive reconciliation step. Iteration order
/// cannot evict or replace another view's requested level.
pub(super) fn collect_lod_requests<'a>(
    models: &BTreeMap<voxy_assets::AssetId, ModelGraphics>,
    views: impl IntoIterator<Item = LodViewRequest<'a>>,
) -> BTreeMap<voxy_assets::AssetId, std::collections::BTreeSet<usize>> {
    let mut requested = BTreeMap::<_, std::collections::BTreeSet<_>>::new();
    for view in views {
        if let Some(model) = models.get(view.asset)
            && let Some(level) = model.geometry.desired_for_view(
                view.camera,
                view.world,
                view.viewport,
                view.previous,
            )
        {
            requested
                .entry(view.asset.clone())
                .or_default()
                .insert(level);
        }
    }
    requested
}

pub(super) fn reconcile_lod_residency(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    models: &mut BTreeMap<voxy_assets::AssetId, ModelGraphics>,
    requested: &BTreeMap<voxy_assets::AssetId, std::collections::BTreeSet<usize>>,
    other_bytes: u64,
    budget: u64,
) -> (
    u64,
    std::collections::BTreeSet<(voxy_assets::AssetId, usize)>,
) {
    let mandatory = other_bytes
        + models
            .values()
            .map(|model| {
                model.geometry_bytes() - model.geometry.allocation_bytes()
                    + model.geometry.base().allocation_bytes()
            })
            .sum::<u64>();
    let mut candidates = Vec::new();
    for (asset, levels) in requested {
        if let Some(ModelGraphics {
            geometry: ModelGeometry::Lod { bundle, .. },
            ..
        }) = models.get(asset)
        {
            for (round, &level) in levels.iter().rev().filter(|&&level| level != 0).enumerate() {
                if let Some(metadata) = bundle.level_metadata(level) {
                    let bytes = u64::from(metadata.index_count) * 4;
                    let saved = u64::from(
                        bundle.level_metadata(0).unwrap().index_count - metadata.index_count,
                    );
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
    let mut admitted = BTreeMap::<voxy_assets::AssetId, std::collections::BTreeSet<usize>>::new();
    let mut pending = std::collections::BTreeSet::new();
    for (_, asset, level, bytes, _, _) in candidates {
        if bytes <= available {
            available -= bytes;
            admitted.entry(asset).or_default().insert(level);
        } else {
            pending.insert((asset, level));
        }
    }
    let empty = std::collections::BTreeSet::new();
    for (asset, model) in models.iter_mut() {
        model
            .geometry
            .evict_unrequested(admitted.get(asset).unwrap_or(&empty));
    }
    let mut live = other_bytes
        + models
            .values()
            .map(ModelGraphics::geometry_bytes)
            .sum::<u64>();
    for (asset, levels) in &admitted {
        if let Some(model) = models.get_mut(asset) {
            for &level in levels {
                let before = model.geometry.allocation_bytes();
                let available = budget.saturating_sub(live.saturating_sub(before));
                if model
                    .geometry
                    .ensure_level(renderer, device, level, available)
                    .is_err()
                {
                    pending.insert((asset.clone(), level));
                }
                live += model.geometry.allocation_bytes() - before;
            }
        }
    }
    (live, pending)
}

#[cfg(test)]
mod tests {
    #[test]
    fn animated_preview_preserves_primitive_colors_and_accounts_all_allocations() {
        use super::*;
        let bytes = include_bytes!("../../voxy_render/examples/assets/fox/Fox.glb");
        let gltf = gltf::Gltf::from_slice(bytes).unwrap();
        let mut model = voxy_model::ModelAsset::parse(
            bytes,
            &[gltf.blob.as_deref().unwrap()],
            voxy_model::ModelLimits::default(),
        )
        .unwrap();
        let original = model.primitives[0].clone();
        model.primitives[0].color = [1., 0., 0., 1.];
        model.primitives.push(original);
        model.primitives[1].color = [0., 0., 1., 1.];
        let meshes = model.scene_meshes(&model.skeleton.bind_pose()).unwrap();
        let asset = EditorAsset {
            mesh: meshes[0].clone(),
            lod: None,
            animated: Some(Arc::new(model)),
            skinned_lod: None,
            nodes: vec![],
            images: vec![],
            texture: None,
            part_lods: Default::default(),
            part_textures: Default::default(),
        };
        let preview = ModelGraphics::preview_meshes(&asset).unwrap();
        assert_eq!(preview.len(), 2);
        assert!(
            preview[0]
                .vertices()
                .iter()
                .all(|v| v.color == [1., 0., 0., 1.])
        );
        assert!(
            preview[1]
                .vertices()
                .iter()
                .all(|v| v.color == [0., 0., 1., 1.])
        );
        let (device, _) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let graphics = ModelGraphics {
            geometry: ModelGeometry::Single(renderer.upload_mesh(&device, &asset.mesh).unwrap()),
            outline: selection_outline(&asset.mesh)
                .ok()
                .map(|m| renderer.upload_mesh(&device, &m).unwrap()),
            parts: BTreeMap::new(),
            whole_texture: None,
            whole_parts: Vec::new(),
            part_lods: BTreeMap::new(),
            animated_preview: preview
                .iter()
                .map(|m| renderer.upload_mesh(&device, m).unwrap())
                .collect(),
            animated_textures: vec![None, None],
            animated_model: asset.animated.clone(),
            animated_lod: None,
            _images: vec![],
            publication: None,
        };
        assert_eq!(
            graphics.geometry_bytes(),
            ModelGraphics::geometry_estimate(&asset)
        );
        assert!(graphics.geometry_residency_valid(&asset));
        let mut single = asset.clone();
        Arc::make_mut(single.animated.as_mut().unwrap())
            .primitives
            .truncate(1);
        assert!(ModelGraphics::preview_meshes(&single).unwrap().is_empty());
        let extra: u64 = preview
            .iter()
            .map(SceneRenderer::mesh_allocation_bytes)
            .sum();
        assert_eq!(
            ModelGraphics::geometry_estimate(&asset) - ModelGraphics::geometry_estimate(&single),
            extra
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn global_lod_admission_retains_all_requests_and_recovers_after_eviction() {
        use super::*;
        use std::collections::BTreeSet;
        let (device, _) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let positions = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        let mesh = voxy_render::SceneMesh::new(
            positions
                .map(|position| voxy_render::SceneVertex {
                    position,
                    uv: [0.; 2],
                    color: [1.; 4],
                })
                .to_vec(),
            vec![0, 1, 2],
        )
        .unwrap();
        let d = voxy_render::LOD_BARYCENTRIC_DENOMINATOR;
        let witness = voxy_render::LodTriangleWitness {
            target_triangle: 0,
            weights: [[d, 0, 0], [0, d, 0], [0, 0, d]],
        };
        let variant = || voxy_render::CertifiedLodVariant {
            indices: vec![0, 1, 2],
            source_to_variant: vec![witness],
            variant_to_source: vec![witness],
        };
        let source = Arc::new(
            voxy_render::CertifiedLodIndexSet::new(
                positions.to_vec(),
                vec![0, 1, 2],
                vec![variant(), variant()],
            )
            .unwrap(),
        );
        let model = || ModelGraphics {
            geometry: ModelGeometry::Lod {
                bundle: renderer
                    .upload_streaming_certified_lod_mesh(&device, &mesh, source.clone())
                    .unwrap(),
                min: glam::Vec3::ZERO,
                max: glam::Vec3::ONE,
            },
            outline: None,
            parts: BTreeMap::new(),
            whole_texture: None,
            whole_parts: Vec::new(),
            part_lods: BTreeMap::new(),
            animated_preview: vec![],
            animated_textures: vec![],
            animated_model: None,
            animated_lod: None,
            _images: vec![],
            publication: None,
        };
        let a = voxy_assets::AssetId("a".into());
        let b = voxy_assets::AssetId("b".into());
        let mut models = BTreeMap::from([(a.clone(), model()), (b.clone(), model())]);
        let base = models
            .values()
            .map(ModelGraphics::geometry_bytes)
            .sum::<u64>();
        // Residency wins equal-quality ties even when its asset sorts later.
        let only_b = BTreeMap::from([(b.clone(), BTreeSet::from([1]))]);
        let (_, pending) =
            reconcile_lod_residency(&renderer, &device, &mut models, &only_b, 64, base + 64 + 12);
        assert!(pending.is_empty());
        let both = BTreeMap::from([
            (a.clone(), BTreeSet::from([1])),
            (b.clone(), BTreeSet::from([1])),
        ]);
        let (live, pending) =
            reconcile_lod_residency(&renderer, &device, &mut models, &both, 64, base + 64 + 12);
        assert_eq!(live, base + 64 + 12);
        assert_eq!(pending, BTreeSet::from([(a.clone(), 1)]));
        assert_eq!(models[&a].geometry.allocation_bytes(), base / 2);
        assert_eq!(models[&b].geometry.allocation_bytes(), base / 2 + 12);
        // Mandatory bases survive even when the configured budget is too small.
        let (live, pending) =
            reconcile_lod_residency(&renderer, &device, &mut models, &both, 64, 0);
        assert_eq!(live, base + 64);
        assert_eq!(pending, BTreeSet::from([(a.clone(), 1), (b.clone(), 1)]));
        let mut requests = BTreeMap::from([
            (a.clone(), BTreeSet::from([1, 2])),
            (b.clone(), BTreeSet::from([1])),
        ]);
        let (live, pending) = reconcile_lod_residency(
            &renderer,
            &device,
            &mut models,
            &requests,
            64,
            base + 64 + 24,
        );
        assert_eq!(live, base + 64 + 24);
        assert_eq!(pending, BTreeSet::from([(a.clone(), 1)]));
        assert_eq!(models[&a].geometry.allocation_bytes(), base / 2 + 12);
        assert_eq!(models[&b].geometry.allocation_bytes(), base / 2 + 12);
        requests.get_mut(&a).unwrap().remove(&2);
        let (live, pending) = reconcile_lod_residency(
            &renderer,
            &device,
            &mut models,
            &requests,
            64,
            base + 64 + 24,
        );
        assert_eq!(live, base + 64 + 24);
        assert!(pending.is_empty());
        assert_eq!(models[&a].geometry.allocation_bytes(), base / 2 + 12);
        assert_eq!(models[&b].geometry.allocation_bytes(), base / 2 + 12);
        let (live, pending) = reconcile_lod_residency(
            &renderer,
            &device,
            &mut models,
            &BTreeMap::new(),
            64,
            base + 64,
        );
        assert_eq!(live, base + 64);
        assert!(pending.is_empty());
        assert_eq!(models[&a].geometry.base().index_count(), 3);
        requests.get_mut(&a).unwrap().insert(2);
        let (live, pending) = reconcile_lod_residency(
            &renderer,
            &device,
            &mut models,
            &requests,
            64,
            base + 64 + 36,
        );
        assert_eq!(live, base + 64 + 36);
        assert!(pending.is_empty());
        // Contracting a populated budget still gives each model its first level.
        // Repeating reconciliation must preserve the admitted set and byte count.
        for _ in 0..2 {
            let (live, pending) = reconcile_lod_residency(
                &renderer,
                &device,
                &mut models,
                &requests,
                64,
                base + 64 + 24,
            );
            assert_eq!(live, base + 64 + 24);
            assert_eq!(pending, BTreeSet::from([(a.clone(), 1)]));
            let ModelGeometry::Lod {
                bundle: a_bundle, ..
            } = &models[&a].geometry
            else {
                panic!("expected LOD model");
            };
            let ModelGeometry::Lod {
                bundle: b_bundle, ..
            } = &models[&b].geometry
            else {
                panic!("expected LOD model");
            };
            assert!(a_bundle.level(1).is_none());
            assert!(a_bundle.level(2).is_some());
            assert!(b_bundle.level(1).is_some());
        }
        let (live, pending) = reconcile_lod_residency(
            &renderer,
            &device,
            &mut models,
            &requests,
            64,
            base + 64 + 36,
        );
        assert_eq!(live, base + 64 + 36);
        assert!(pending.is_empty());
        // A certified reduction outranks a zero-saving level even if its asset
        // sorts later and the zero-saving level is already resident.
        let quad_positions = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [1., 1., 0.]];
        let quad = voxy_render::SceneMesh::new(
            quad_positions
                .map(|position| voxy_render::SceneVertex {
                    position,
                    uv: [0.; 2],
                    color: [1.; 4],
                })
                .to_vec(),
            vec![0, 1, 3, 0, 3, 2],
        )
        .unwrap();
        let quad_source = Arc::new(
            voxy_render::CertifiedLodIndexSet::new(
                quad_positions.to_vec(),
                vec![0, 1, 3, 0, 3, 2],
                vec![voxy_render::CertifiedLodVariant {
                    indices: vec![0, 1, 2],
                    source_to_variant: vec![
                        voxy_render::LodTriangleWitness {
                            target_triangle: 0,
                            weights: [[d, 0, 0], [0, d, 0], [0, d / 2, d / 2]],
                        },
                        voxy_render::LodTriangleWitness {
                            target_triangle: 0,
                            weights: [[d, 0, 0], [0, d / 2, d / 2], [0, 0, d]],
                        },
                    ],
                    variant_to_source: vec![voxy_render::LodTriangleWitness {
                        target_triangle: 0,
                        weights: [[d, 0, 0], [0, d, 0], [d / 2, 0, d / 2]],
                    }],
                }],
            )
            .unwrap(),
        );
        let mut efficient = BTreeMap::from([
            (a.clone(), model()),
            (
                b.clone(),
                ModelGraphics {
                    geometry: ModelGeometry::Lod {
                        bundle: renderer
                            .upload_streaming_certified_lod_mesh(&device, &quad, quad_source)
                            .unwrap(),
                        min: glam::Vec3::ZERO,
                        max: glam::Vec3::ONE,
                    },
                    outline: None,
                    parts: BTreeMap::new(),
                    whole_texture: None,
                    whole_parts: Vec::new(),
                    part_lods: BTreeMap::new(),
                    animated_preview: vec![],
                    animated_textures: vec![],
                    animated_model: None,
                    animated_lod: None,
                    _images: vec![],
                    publication: None,
                },
            ),
        ]);
        let mandatory = efficient
            .values()
            .map(ModelGraphics::geometry_bytes)
            .sum::<u64>();
        let only_a = BTreeMap::from([(a.clone(), BTreeSet::from([1]))]);
        let (_, pending) = reconcile_lod_residency(
            &renderer,
            &device,
            &mut efficient,
            &only_a,
            0,
            mandatory + 12,
        );
        assert!(pending.is_empty());
        let (live, pending) =
            reconcile_lod_residency(&renderer, &device, &mut efficient, &both, 0, mandatory + 12);
        assert_eq!(live, mandatory + 12);
        assert_eq!(pending, BTreeSet::from([(a.clone(), 1)]));
        let ModelGeometry::Lod { bundle, .. } = &efficient[&b].geometry else {
            panic!("expected LOD");
        };
        assert!(bundle.level(1).is_some());
        let camera = |half: f32| voxy_render::SceneCamera {
            eye: glam::Vec3::new(0.5, 0.5, 5.),
            target: glam::Vec3::new(0.5, 0.5, 0.),
            up: glam::Vec3::Y,
            projection: voxy_render::SceneProjection::Orthographic {
                left: -half,
                right: half,
                bottom: -half,
                top: half,
                near: 0.1,
                far: 100.,
            },
        };
        let views = || {
            [
                LodViewRequest {
                    asset: &b,
                    camera: Some(camera(1.)),
                    world: glam::Mat4::IDENTITY,
                    viewport: [512, 512],
                    previous: None,
                },
                LodViewRequest {
                    asset: &b,
                    camera: Some(camera(1000.)),
                    world: glam::Mat4::IDENTITY,
                    viewport: [512, 512],
                    previous: None,
                },
            ]
        };
        let union = collect_lod_requests(&efficient, views());
        assert_eq!(union, BTreeMap::from([(b.clone(), BTreeSet::from([0, 1]))]));
        assert_eq!(
            union,
            collect_lod_requests(&efficient, views().into_iter().rev())
        );
        let (live, pending) = reconcile_lod_residency(
            &renderer,
            &device,
            &mut efficient,
            &union,
            0,
            mandatory + 12,
        );
        assert_eq!(live, mandatory + 12);
        assert!(pending.is_empty());
        let mut near_history = voxy_render::SceneLodHistory::default();
        let mut far_history = voxy_render::SceneLodHistory::default();
        for _ in 0..2 {
            assert_eq!(
                efficient[&b]
                    .geometry
                    .for_view(
                        Some(camera(1.)),
                        glam::Mat4::IDENTITY,
                        [512, 512],
                        &mut near_history,
                    )
                    .index_count(),
                6
            );
            assert_eq!(
                efficient[&b]
                    .geometry
                    .for_view(
                        Some(camera(1000.)),
                        glam::Mat4::IDENTITY,
                        [512, 512],
                        &mut far_history,
                    )
                    .index_count(),
                3
            );
            assert_eq!(near_history.previous(), Some(0));
            assert_eq!(far_history.previous(), Some(1));
        }
        let outline = selection_outline(&mesh).unwrap();
        models.get_mut(&a).unwrap().outline =
            Some(renderer.upload_mesh(&device, &outline).unwrap());
        let asset = EditorAsset {
            mesh,
            lod: Some(source),
            animated: None,
            skinned_lod: None,
            nodes: vec![],
            images: vec![],
            texture: None,
            part_lods: Default::default(),
            part_textures: Default::default(),
        };
        assert!(models[&a].geometry_residency_valid(&asset));
        models.get_mut(&a).unwrap().outline = None;
        assert!(!models[&a].geometry_residency_valid(&asset));
    }
    use super::*;
    #[test]
    fn concurrent_ui_admission_keeps_both_budgets_and_rejects_texture_aliases() {
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let upload = |cache: &mut ResidencyCache, red| {
            let image =
                voxy_render::ImageAsset::from_rgba(1, 1, vec![red, 0, 0, 255], Default::default())
                    .unwrap();
            cache
                .get_or_upload_on(&renderer, &device, &queue, &image)
                .unwrap()
        };
        let mut live = ResidencyCache::with_budget(8);
        live.geometry_budget = 10;
        let mut staged = live.fork_for_upload();
        let mut ui = live.fork_for_ui().fork_for_ui();
        assert!(Arc::ptr_eq(
            live.model_destination(),
            ui.model_destination()
        ));
        assert!(!Arc::ptr_eq(
            staged.model_destination(),
            ui.model_destination()
        ));
        let model = upload(&mut staged, 1);
        let glyph = upload(&mut ui, 2);
        let state = ui.state();
        assert!(!staged.admit_concurrent_draws(&ui, 7, 3, 4));
        assert!(!staged.admit_concurrent_draws(&ui, 1, 3, 4));
        assert!(staged.admit_concurrent_draws(&ui, 6, 3, 4));
        assert_eq!(staged.geometry_live, 7);
        assert_eq!(staged.live_bytes(), 8);
        assert!(Arc::ptr_eq(&glyph, &upload(&mut staged, 2)));
        assert!(Arc::ptr_eq(&model, &upload(&mut staged, 1)));
        assert_eq!(ui.state(), state);
        let extra = upload(&mut ui, 3);
        assert!(
            !staged
                .fork_for_upload()
                .admit_concurrent_draws(&ui, 6, 3, 4)
        );
        drop(extra);
        let duplicate = upload(&mut ui, 1);
        assert!(!Arc::ptr_eq(&model, &duplicate));
        assert!(!staged.admit_concurrent_draws(&ui, 6, 3, 4));
    }

    #[test]
    fn deferral_wakes_on_source_budget_or_residency_change() {
        let source = || {
            Arc::new(
                voxy_assets::ImportInputs::new(1, 1)
                    .finish(
                        EditorAsset {
                            lod: None,
                            animated: None,
                            skinned_lod: None,
                            mesh: voxy_render::SceneMesh::quad([1.; 4]),
                            nodes: vec![],
                            images: vec![],
                            texture: None,
                            part_lods: Default::default(),
                            part_textures: Default::default(),
                        },
                        |_, _| Ok(vec![]),
                    )
                    .unwrap(),
            )
        };
        let first = source();
        let other = source();
        let mut cache = ResidencyCache::with_budget(4);
        let deferred = DeferredUpload::new(&first, &cache, "pressure".into());
        assert!(deferred.blocks(&Arc::clone(&first), &cache));
        assert!(!deferred.blocks(&other, &cache));
        let replacement = cache.fork_for_upload();
        assert_eq!(cache.state(), replacement.state());
        assert!(!Arc::ptr_eq(&cache.identity(), &replacement.identity()));
        assert!(!deferred.blocks(&first, &replacement));

        assert_eq!(Arc::strong_count(&first), 1);
        cache.budget = 8;
        assert!(!deferred.blocks(&first, &cache));
        cache.budget = 4;
        cache.geometry_live = 1;
        assert!(!deferred.blocks(&first, &cache));
        cache.geometry_live = 0;
        cache.geometry_budget += 1;
        assert!(!deferred.blocks(&first, &cache));
        cache.geometry_budget -= 1;
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let image = Arc::new(
            renderer
                .upload_texture(&device, &queue, 1, 1, &[255; 4])
                .unwrap(),
        );
        cache.images.insert([0; 32], (Arc::downgrade(&image), 4));
        let occupied = DeferredUpload::new(&first, &cache, "pressure".into());
        drop(image);
        cache.prune();
        assert!(!occupied.blocks(&first, &cache));
        assert!(!deferred.blocks(&first, &cache));
    }
    #[test]
    fn residency_drops_with_last_owner_and_dead_entries_are_pruned() {
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let image = Arc::new(
            renderer
                .upload_texture(&device, &queue, 1, 1, &[255; 4])
                .unwrap(),
        );
        let owner = Arc::clone(&image);
        let mut cache = ResidencyCache::default();
        cache.images.insert([0; 32], (Arc::downgrade(&image), 4));
        cache.budget = 4;
        assert!(cache.admit(0).is_ok());
        assert!(cache.admit(1).is_err());
        assert_eq!(mip_bytes(4, 4), 84);
        assert_eq!(mip_bytes(1, 4), 28);
        drop(image);
        cache.prune();
        assert_eq!(cache.images.len(), 1);
        drop(owner);
        assert!(cache.images[&[0; 32]].0.upgrade().is_none());
        cache.prune();
        assert!(cache.images.is_empty());
        assert!(cache.admit(4).is_ok());
    }

    #[test]
    fn texture_bindings_and_part_lods_upload_within_geometry_residency() {
        let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/engine-status-2026-12-12/vmodel");
        let load = |project: &str, source: &str| -> EditorAsset {
            let root = docs.join(project);
            let provider = voxy_assets::FileInputs::new(&root).unwrap();
            let mut inputs = voxy_assets::ImportInputs::new(
                crate::import::MODEL_INPUTS,
                crate::import::MODEL_INPUT_BYTES,
            );
            let asset = crate::import::load(
                &voxy_assets::SourcePath::new(source).unwrap(),
                &provider,
                &mut inputs,
            )
            .unwrap();
            inputs
                .finish(asset, |id, limit| provider.read(id, limit))
                .unwrap()
                .value()
                .clone()
        };
        let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let upload = |asset: &EditorAsset| {
            let mut cache = ResidencyCache {
                geometry_budget: 256 * 1024 * 1024,
                ..ResidencyCache::default()
            };
            ModelGraphics::upload_on(&renderer, &device, &queue, asset, &mut cache).unwrap()
        };
        let textured = load("textured/project", "model.vmodel");
        let graphics = upload(&textured);
        assert!(graphics.whole_texture.is_some());
        assert!(graphics.whole_parts.is_empty());
        assert!(graphics.part_lods.is_empty());
        assert!(graphics.geometry_residency_valid(&textured));
        let obj = load("textured/project", "obj.vmodel");
        let graphics = upload(&obj);
        assert!(graphics.whole_texture.is_some());
        assert!(graphics.geometry_residency_valid(&obj));
        // Raw textured glTF keeps per-node grouped whole draws.
        let raw = load("textured/project", "base.glb");
        let graphics = upload(&raw);
        assert!(graphics.whole_texture.is_none());
        assert_eq!(graphics.whole_parts.len(), 1);
        assert!(graphics.parts[&0].texture.is_some());
        assert!(graphics.geometry_residency_valid(&raw));
        // Per-part static certificates upload eagerly with all levels resident.
        let parts = load("parts-lod/project", "model.vmodel");
        let graphics = upload(&parts);
        assert!(graphics.whole_texture.is_none());
        assert!(graphics.whole_parts.is_empty());
        assert_eq!(graphics.part_lods.len(), 2);
        assert_eq!(graphics.part_lods[&1].bundle.level_count(), 2);
        assert_eq!(graphics.part_lods[&2].bundle.level_count(), 2);
        assert!(
            graphics.part_lods[&1]
                .bundle
                .has_certified_geometric_errors()
        );
        assert!(graphics.geometry_residency_valid(&parts));
    }
}

#[cfg(test)]
#[path = "gpu_model_sampler_tests.rs"]
pub(crate) mod sampler_tests;

#[path = "gpu_model_batch.rs"]
pub(crate) mod batch;

#[path = "gpu_model_restore.rs"]
pub(crate) mod restore;
