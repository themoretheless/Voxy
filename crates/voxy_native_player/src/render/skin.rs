//! One immutable skin per model primitive, independent palettes per owner.
//! Validate all poses and stage CPU-only geometry before touching live palettes.
use super::lod::{MODEL_LOD_POLICY, SECONDARY_VIEW};
use super::{
    DrawSlot, ModelAsset, ModelGeometry, SceneGeometry, SceneMesh, SceneRenderer, UploadedModel,
};
use glam::Mat4;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use voxy_animation::AnimatorFrame;
use voxy_model_runtime::AnimationRuntime;
use voxy_render::{
    PreparedSkinnedLod, SceneCamera, SceneSkinError, SceneSkinInstance, SceneSkinLodLevel,
    SceneSkinSource, SceneSkinner, SkinnedLodMesh,
};
use voxy_scene::SceneGraph;

type Models = BTreeMap<(String, Option<u32>), UploadedModel>;

pub(super) struct Scene<'a> {
    pub slots: &'a [DrawSlot],
    pub models: &'a Models,
    pub graph: &'a SceneGraph,
    pub animations: &'a AnimationRuntime,
}

#[derive(Default)]
pub(super) struct Skins {
    skinner: Option<Arc<SceneSkinner>>,
    owners: Vec<Owner>,
    resident: u64,
    budget: u64,
}

#[derive(Default)]
struct Owner {
    instances: Vec<Option<SceneSkinInstance>>,
    current: Frame,
    skinned_lod: Option<Arc<SkinnedLodMesh>>,
    lod_color: [f32; 4],
    prepared_lod: Option<PreparedSkinnedLod>,
    lod_levels: BTreeMap<usize, SkinnedLodGeometry>,
    lod_history: [Option<usize>; 2],
}

#[derive(Debug)]
enum SkinnedLodGeometry {
    Gpu(SceneSkinLodLevel),
    Cpu(SceneGeometry),
}

impl SkinnedLodGeometry {
    fn geometry(&self) -> &SceneGeometry {
        match self {
            Self::Gpu(level) => level.geometry(),
            Self::Cpu(geometry) => geometry,
        }
    }

    fn bytes(&self) -> u64 {
        match self {
            Self::Gpu(level) => level.index_allocation_bytes(),
            Self::Cpu(geometry) => geometry.allocation_bytes(),
        }
    }
}

impl Owner {
    fn lod_bytes(&self) -> u64 {
        self.lod_levels
            .values()
            .map(SkinnedLodGeometry::bytes)
            .sum()
    }
}

#[derive(Default)]
struct Frame {
    baked: Vec<Option<SceneGeometry>>,
    baked_bytes: u64,
    pose: Option<Arc<AnimatorFrame>>,
    weights: Vec<Vec<f32>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Backend {
    Auto,
    Gpu,
    Cpu,
}

impl Backend {
    fn configured() -> Result<Self, String> {
        match std::env::var("VOXY_PLAYER_SKINNING").as_deref() {
            Err(std::env::VarError::NotPresent) | Ok("auto") => Ok(Self::Auto),
            Ok("cpu") => Ok(Self::Cpu),
            Ok("gpu") => Ok(Self::Gpu),
            _ => Err("VOXY_PLAYER_SKINNING expects auto, gpu or cpu".into()),
        }
    }
}

fn skinner(
    renderer: &SceneRenderer,
    backend: Backend,
) -> Result<Option<Arc<SceneSkinner>>, String> {
    if backend == Backend::Cpu {
        return Ok(None);
    }
    match SceneSkinner::new(renderer) {
        Ok(skinner) => Ok(Some(Arc::new(skinner))),
        Err(SceneSkinError::Unsupported) if backend == Backend::Auto => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Both skinning programs, compiled before any scene asks for them. A host
/// without them reports the reason when a scene first needs one.
pub(super) fn compile(renderer: &SceneRenderer) -> Option<Arc<SceneSkinner>> {
    let compiled = skinner(renderer, Backend::configured().ok()?).ok()??;
    compiled.warm_morph();
    Some(compiled)
}

impl Skins {
    pub fn build(
        renderer: &SceneRenderer,
        slots: &[DrawSlot],
        models: &Models,
        compiled: &mut Option<Arc<SceneSkinner>>,
    ) -> Result<Self, String> {
        if !models.values().any(|m| m.animated.is_some()) {
            return Ok(Self::default());
        }
        let budget = std::env::var("VOXY_GPU_GEOMETRY_BUDGET_BYTES")
            .map_or(Ok(256 * 1024 * 1024), |s| s.parse::<u64>())
            .map_err(|e| e.to_string())?;
        let backend = Backend::configured()?;
        if compiled.is_none() {
            *compiled = skinner(renderer, backend)?;
        }
        let skinner = compiled.clone().filter(|_| backend != Backend::Cpu);
        Self::upload_with(renderer, slots, models, budget, backend, skinner)
    }

    #[cfg(test)]
    fn upload(
        renderer: &SceneRenderer,
        slots: &[DrawSlot],
        models: &Models,
        budget: u64,
        backend: Backend,
    ) -> Result<Self, String> {
        let skinner = skinner(renderer, backend)?;
        Self::upload_with(renderer, slots, models, budget, backend, skinner)
    }

    fn upload_with(
        renderer: &SceneRenderer,
        slots: &[DrawSlot],
        models: &Models,
        budget: u64,
        backend: Backend,
        skinner: Option<Arc<SceneSkinner>>,
    ) -> Result<Self, String> {
        let mut sources = BTreeMap::new();
        let mut owners = Vec::with_capacity(slots.len());
        let mut resident = 0;
        for slot in slots {
            let mut owner = Owner::default();
            let uploaded = &models[&slot.asset];
            if let Some(asset) = &uploaded.animated {
                owner.skinned_lod.clone_from(&uploaded.skinned_lod);
                if let Some(source) = &owner.skinned_lod {
                    validate_skinned_lod(asset, source)?;
                    owner.lod_color = asset.primitives[0].color;
                }
                owner.instances = if let Some(skinner) = &skinner {
                    // This table only lives for this immutable set of models.
                    let source = match sources.entry(&slot.asset) {
                        std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
                            Sources::upload(asset, skinner, &mut resident, budget, backend)?,
                        ),
                        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                    };
                    source.instantiate(renderer, asset, skinner, &mut resident, budget)?
                } else {
                    asset.primitives.iter().map(|_| None).collect()
                };
            }
            owners.push(owner);
        }
        Ok(Self {
            skinner,
            owners,
            resident,
            budget,
        })
    }

    pub fn prepare(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        Scene {
            slots,
            models,
            graph,
            animations,
        }: Scene<'_>,
        timing: &mut Option<voxy_render::FrameTimestamps<'_>>,
    ) -> Result<(), String> {
        if self.owners.is_empty() {
            return Ok(());
        }
        if self.owners.len() != slots.len() {
            return Err("animation owners changed during publication".into());
        }
        if self.skinner.is_none() {
            for owner in &mut self.owners {
                owner.lod_levels.clear();
            }
        }
        let mut live = self.resident;
        for owner in &self.owners {
            live = live
                .saturating_add(owner.current.baked_bytes)
                .saturating_add(owner.lod_bytes());
        }
        let mut candidates = Vec::with_capacity(slots.len());
        for (owner, slot) in self.owners.iter().zip(slots) {
            let mut next = Frame::default();
            if let Some(model) = &models[&slot.asset].animated
                && graph
                    .active_in_hierarchy(slot.owner)
                    .map_err(|e| e.to_string())?
            {
                let sample = Frame::sample(model, graph, slot, animations)?;
                let cpu = next.prepare(sample, model, &owner.instances)?;
                for (i, mesh) in cpu.into_iter().flatten().enumerate() {
                    if next.pose.is_some() && owner.instances[i].is_some() {
                        next.baked.push(None);
                        continue;
                    }
                    let mesh = material_coordinates(model, i, mesh)?;
                    let bytes = SceneRenderer::mesh_allocation_bytes(&mesh);
                    live = live
                        .checked_add(bytes)
                        .filter(|&n| n <= self.budget)
                        .ok_or("animation geometry budget exceeded")?;
                    let uploaded = renderer
                        .upload_mesh(device, &mesh)
                        .map_err(|e| e.to_string())?;
                    next.baked_bytes += bytes;
                    next.baked.push(Some(uploaded));
                }
            }
            candidates.push(next);
        }
        if let Some(skinner) = &self.skinner {
            let mut poses = Vec::new();
            for (owner, next) in self.owners.iter().zip(&candidates) {
                let Some(frame) = &next.pose else { continue };
                for (instance, weights) in owner.instances.iter().zip(&next.weights) {
                    let Some(instance) = instance else { continue };
                    let pose = if weights.is_empty() {
                        skinner.prepare_pose(instance, &frame.skin_matrices)
                    } else {
                        skinner.prepare_morph_pose(instance, &frame.skin_matrices, weights)
                    };
                    poses.push(pose.map_err(|e| e.to_string())?);
                }
            }
            if !poses.is_empty() {
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("standalone model palettes"),
                });
                skinner
                    .encode_prepared_poses_batch_timed(queue, &mut encoder, &poses, timing)
                    .map_err(|e| e.to_string())?;
                queue.submit([encoder.finish()]);
            }
        }
        for (owner, next) in self.owners.iter_mut().zip(candidates) {
            owner.current = next;
        }
        Ok(())
    }

    pub fn geometry(&self, slot: usize, primitive: usize) -> Result<&SceneGeometry, String> {
        let owner = self.owners.get(slot).ok_or("missing animation owner")?;
        let frame = &owner.current;
        if let Some(Some(mesh)) = frame.baked.get(primitive) {
            return Ok(mesh);
        }
        if frame.pose.is_some()
            && let Some(Some(skin)) = owner.instances.get(primitive)
        {
            return Ok(skin.geometry());
        }
        Err("missing animated primitive".into())
    }

    pub fn geometry_for_view(
        &self,
        slot: usize,
        primitive: usize,
        view: u8,
    ) -> Result<&SceneGeometry, String> {
        let owner = self.owners.get(slot).ok_or("missing animation owner")?;
        if primitive == 0
            && let Some(Some(level)) = owner.lod_history.get(usize::from(view))
            && *level > 0
            && let Some(geometry) = owner.lod_levels.get(level)
        {
            return Ok(geometry.geometry());
        }
        self.geometry(slot, primitive)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "per-owner/per-view skinned LOD admission, eviction and fallback run in one ordered pass"
    )]
    pub fn select_lod(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        worlds: &[Option<Mat4>],
        views: &[(u8, SceneCamera, [u32; 2])],
    ) -> Result<(), String> {
        if self.owners.is_empty() {
            return Ok(());
        }
        if self.owners.len() != worlds.len() {
            return Err("animation owners changed during LOD selection".into());
        }
        let has_secondary = views.iter().any(|(view, _, _)| *view == SECONDARY_VIEW);
        if !has_secondary {
            for owner in &mut self.owners {
                owner.lod_history[usize::from(SECONDARY_VIEW)] = None;
            }
        }
        let mut live = self.resident;
        for owner in &self.owners {
            live = live.saturating_add(owner.current.baked_bytes);
        }
        let budget = self.budget;
        let skinner = self.skinner.as_deref();
        for (slot, owner) in self.owners.iter_mut().enumerate() {
            let Some(source) = owner.skinned_lod.clone() else {
                continue;
            };
            let world = worlds.get(slot).copied().flatten();
            let frame = owner.current.pose.clone();
            let weights: Vec<f32> = owner.current.weights.first().cloned().unwrap_or_default();
            if let (Some(world), Some(frame)) = (world, &frame) {
                let joints = &frame.skin_matrices;
                let needs_prepare = owner.prepared_lod.as_ref().is_none_or(|posed| {
                    posed.model() != world
                        || posed.joints() != joints.as_slice()
                        || posed.weights() != weights.as_slice()
                });
                if needs_prepare {
                    // CPU-baked level geometry embeds the previous pose/weights;
                    // GPU levels share the owner's stream so only their indices
                    // remain reusable across pose changes.
                    owner
                        .lod_levels
                        .retain(|_, geometry| matches!(geometry, SkinnedLodGeometry::Gpu(_)));
                    match source.prepare_morph(joints, world, &weights) {
                        Ok(posed) => owner.prepared_lod = Some(posed),
                        Err(_) => {
                            // Uncertified weights or a failed pose membership
                            // fall back to exact base geometry for every view.
                            owner.prepared_lod = None;
                            owner.lod_history = [Some(0), has_secondary.then_some(0)];
                            owner.lod_levels.clear();
                            continue;
                        }
                    }
                }
                let Some(posed) = owner.prepared_lod.as_ref() else {
                    owner.lod_history = [Some(0), has_secondary.then_some(0)];
                    owner.lod_levels.clear();
                    continue;
                };
                let mut desired_by_view = Vec::with_capacity(views.len());
                for &(view, camera, viewport) in views {
                    let index = usize::from(view);
                    if index < owner.lod_history.len() {
                        let desired = posed
                            .select_for_camera(
                                camera,
                                viewport,
                                MODEL_LOD_POLICY,
                                owner.lod_history[index],
                            )
                            .unwrap_or(0);
                        desired_by_view.push((index, desired));
                    }
                }
                let wanted: BTreeSet<usize> = desired_by_view
                    .iter()
                    .map(|(_, level)| *level)
                    .filter(|level| *level > 0)
                    .collect();
                owner.lod_levels.retain(|level, _| wanted.contains(level));
                let mut admitted = BTreeSet::new();
                let mut attempted = BTreeSet::new();
                for (index, desired) in desired_by_view {
                    if desired == 0 {
                        owner.lod_history[index] = Some(0);
                        continue;
                    }
                    if !attempted.insert(desired) {
                        owner.lod_history[index] = if admitted.contains(&desired) {
                            Some(desired)
                        } else {
                            Some(0)
                        };
                        continue;
                    }
                    if let Some(geometry) = owner.lod_levels.get(&desired) {
                        let bytes = geometry.bytes();
                        if live.saturating_add(bytes) <= budget {
                            live = live.saturating_add(bytes);
                            admitted.insert(desired);
                            owner.lod_history[index] = Some(desired);
                            continue;
                        }
                        owner.lod_levels.remove(&desired);
                        owner.lod_history[index] = Some(0);
                        continue;
                    }
                    let staged = stage_skinned_lod(
                        skinner,
                        owner.instances.first().and_then(Option::as_ref),
                        owner.lod_color,
                        joints,
                        &source,
                        renderer,
                        device,
                        desired,
                        live,
                        budget,
                        &weights,
                    );
                    match staged {
                        Ok((geometry, bytes)) => {
                            live = live.saturating_add(bytes);
                            owner.lod_levels.insert(desired, geometry);
                            admitted.insert(desired);
                            owner.lod_history[index] = Some(desired);
                        }
                        Err(_) => owner.lod_history[index] = Some(0),
                    }
                }
                owner.lod_levels.retain(|level, _| admitted.contains(level));
            } else {
                owner.lod_history = [None, None];
                owner.lod_levels.clear();
            }
        }
        Ok(())
    }
}

fn validate_skinned_lod(model: &ModelAsset, source: &SkinnedLodMesh) -> Result<(), String> {
    if model.primitives.len() != 1 {
        return Err("skeletal LOD requires one primitive".into());
    }
    let ModelGeometry::Skinned(mesh) = &model.primitives[0].geometry else {
        return Err("animated LOD requires a skinned primitive".into());
    };
    let source_mesh = source.mesh();
    if mesh.vertices() != source_mesh.vertices()
        || mesh.indices() != source_mesh.indices()
        || mesh.joint_count() != source_mesh.joint_count()
    {
        return Err("skeletal LOD source differs from animation model".into());
    }
    if model.has_morph() {
        let names = model
            .morph_target_names(0)
            .map_err(|error| format!("skeletal LOD morph schema: {error}"))?;
        let morph = model
            .morph_source(0)
            .map_err(|error| format!("skeletal LOD morph source: {error}"))?
            .ok_or("skeletal LOD morph source is missing")?;
        if !source.morph_matches(&morph, &names) {
            return Err("skeletal LOD morph source differs from animation model".into());
        }
    } else if source.morph_targets().is_some() {
        return Err("skeletal LOD morph source differs from animation model".into());
    }
    Ok(())
}

fn admit(live: u64, additional: u64, budget: u64) -> Result<(), String> {
    if live > budget || additional > budget.saturating_sub(live) {
        Err("skinned LOD geometry budget exceeded".into())
    } else {
        Ok(())
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "skinned LOD staging joins the skinner, instance, pose and GPU handles"
)]
fn stage_skinned_lod(
    skinner: Option<&SceneSkinner>,
    instance: Option<&SceneSkinInstance>,
    color: [f32; 4],
    joints: &[Mat4],
    source: &SkinnedLodMesh,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    level: usize,
    live: u64,
    budget: u64,
    weights: &[f32],
) -> Result<(SkinnedLodGeometry, u64), String> {
    if let (Some(skinner), Some(instance)) = (skinner, instance) {
        let geometry = skinner
            .create_lod_level(instance, source, level, live, budget)
            .map_err(|error| error.to_string())?;
        let bytes = geometry.index_allocation_bytes();
        Ok((SkinnedLodGeometry::Gpu(geometry), bytes))
    } else {
        let local = source
            .prepare_morph(joints, Mat4::IDENTITY, weights)
            .map_err(|error| error.to_string())?;
        let mesh = local
            .posed_scene_mesh(level, color)
            .map_err(|error| error.to_string())?;
        let mesh = mesh
            .with_material_coordinates(
                source
                    .mesh()
                    .vertices()
                    .iter()
                    .map(|vertex| vertex.position)
                    .collect(),
            )
            .map_err(|error| error.to_string())?;
        let bytes = SceneRenderer::mesh_allocation_bytes(&mesh);
        admit(live, bytes, budget)?;
        let geometry = renderer
            .upload_mesh(device, &mesh)
            .map_err(|error| error.to_string())?;
        Ok((SkinnedLodGeometry::Cpu(geometry), bytes))
    }
}

struct Sources {
    base: AnimatorFrame,
    weights: Vec<Vec<f32>>,
    meshes: Vec<Option<Arc<SceneSkinSource>>>,
}

impl Sources {
    fn upload(
        model: &ModelAsset,
        skinner: &SceneSkinner,
        live: &mut u64,
        budget: u64,
        backend: Backend,
    ) -> Result<Self, String> {
        let base = model.bind_frame().map_err(|e| e.to_string())?;
        let weights = model.frame_weights(&base).map_err(|e| e.to_string())?;
        let mut meshes = Vec::with_capacity(model.primitives.len());
        for (index, part) in model.primitives.iter().enumerate() {
            let ModelGeometry::Skinned(mesh) = &part.geometry else {
                meshes.push(None);
                continue;
            };
            if !weights[index].is_empty() && !skinner.supports_morph() && backend == Backend::Auto {
                meshes.push(None);
                continue;
            }
            let source =
                if let Some(morph) = model.morph_source(index).map_err(|e| e.to_string())? {
                    skinner.upload_morph_source(Arc::new(morph), *live, budget)
                } else {
                    skinner.upload_source(Arc::new(mesh.clone()), *live, budget)
                }
                .map_err(|e| e.to_string())?;
            *live += source.allocation_bytes();
            meshes.push(Some(source));
        }
        Ok(Self {
            base,
            weights,
            meshes,
        })
    }

    fn instantiate(
        &self,
        renderer: &SceneRenderer,
        model: &ModelAsset,
        skinner: &SceneSkinner,
        live: &mut u64,
        budget: u64,
    ) -> Result<Vec<Option<SceneSkinInstance>>, String> {
        self.meshes
            .iter()
            .enumerate()
            .map(|(i, source)| {
                let Some(source) = source else {
                    return Ok(None);
                };
                let matrices = &self.base.skin_matrices;
                let color = model.primitives[i].color;
                let instance = if self.weights[i].is_empty() {
                    skinner.create_instance(
                        renderer,
                        source.clone(),
                        matrices,
                        color,
                        *live,
                        budget,
                    )
                } else {
                    skinner.create_morph_instance(
                        renderer,
                        source.clone(),
                        matrices,
                        &self.weights[i],
                        color,
                        *live,
                        budget,
                    )
                }
                .map_err(|e| e.to_string())?;
                *live += instance.allocation_bytes();
                Ok(Some(instance))
            })
            .collect()
    }
}

impl Frame {
    fn sample(
        model: &Arc<ModelAsset>,
        graph: &SceneGraph,
        slot: &DrawSlot,
        animations: &AnimationRuntime,
    ) -> Result<Arc<AnimatorFrame>, String> {
        if let Some(controller) = graph
            .component::<voxy_model::ModelAnimationGraph>(slot.owner)
            .map_err(|e| e.to_string())?
        {
            return controller
                .frame_for(model)
                .ok_or_else(|| "missing graph pose for this model revision".into());
        }
        if let Some(frame) = animations.frame(slot.owner, model) {
            return Ok(frame);
        }
        if animations.settings(slot.owner).is_some() {
            return Err("missing accepted pose for this model revision".into());
        }
        // A new scene or newly active owner can be drawn before its first
        // fixed tick. The bind pose consumes no animation time or markers.
        model.bind_frame().map(Arc::new).map_err(|e| e.to_string())
    }

    fn prepare(
        &mut self,
        frame: Arc<AnimatorFrame>,
        model: &ModelAsset,
        instances: &[Option<SceneSkinInstance>],
    ) -> Result<Option<Vec<SceneMesh>>, String> {
        self.weights = model.frame_weights(&frame).map_err(|e| e.to_string())?;
        let cpu = instances
            .iter()
            .any(Option::is_none)
            .then(|| model.scene_meshes_frame(&frame))
            .transpose()
            .map_err(|e| e.to_string())?;
        self.pose = Some(frame);
        if self.weights.len() != instances.len()
            || cpu
                .as_ref()
                .is_some_and(|meshes| meshes.len() != instances.len())
        {
            return Err("animated primitive count changed".into());
        }
        Ok(cpu)
    }
}

fn material_coordinates(
    model: &ModelAsset,
    index: usize,
    mesh: SceneMesh,
) -> Result<SceneMesh, String> {
    let coordinates = match &model.primitives[index].geometry {
        ModelGeometry::Static(source) => source.explicit_material_coordinates().map_or_else(
            || source.vertices().iter().map(|v| v.position).collect(),
            <[_]>::to_vec,
        ),
        ModelGeometry::Skinned(source) => source.vertices().iter().map(|v| v.position).collect(),
    };
    mesh.with_material_coordinates(coordinates)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
#[path = "skin_tests.rs"]
mod tests;
