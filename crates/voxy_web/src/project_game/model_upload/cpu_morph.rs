//! CPU morph evaluation and CPU skinning fallback for backends without compute
//! skinning (WebGL). Whole-model frames are evaluated through the shared
//! `ModelAsset::scene_meshes_frame` CPU path, which applies morph weights,
//! skinning, node transforms, normals and primitive colors consistently.
use super::super::{ClipOverride, PartGeometry, ProjectInstance, ProjectModel, error};
use std::collections::BTreeMap;
use voxy_assets::AssetId;
use voxy_render::SceneRenderer;
use voxy_scene::NodeId;
use wasm_bindgen::JsValue;

fn sum_bytes(bytes: &[u64]) -> u64 {
    bytes.iter().copied().fold(0u64, u64::saturating_add)
}

/// Rebakes CPU-morphed parts for active instances when their pose changes and
/// swaps geometry only after every new mesh uploads, keeping the 128 MiB
/// model-geometry budget bounded (old meshes are refunded on commit).
#[expect(
    clippy::too_many_arguments,
    reason = "browser CPU morph prepass joins pose overrides and the shared geometry budget"
)]
pub(crate) fn prepare_cpu_morph(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    models: &BTreeMap<AssetId, ProjectModel>,
    instances: &mut [ProjectInstance],
    worlds: &[Option<glam::Mat4>],
    overrides: &BTreeMap<NodeId, ClipOverride>,
    tick: u64,
    update_skins: bool,
    remaining_geometry: &mut u64,
) -> Result<(), JsValue> {
    for (slot, instance) in instances.iter_mut().enumerate() {
        if instance.part.is_some() {
            continue;
        }
        let Some(model) = models.get(&instance.asset) else {
            continue;
        };
        let has_cpu_morph = model
            .parts
            .iter()
            .any(|part| matches!(part.geometry, PartGeometry::CpuMorph));
        if !has_cpu_morph || worlds.get(slot).copied().flatten().is_none() {
            continue;
        }
        let Some(animation) = model.animation.as_ref() else {
            continue;
        };
        let missing = model.parts.iter().enumerate().any(|(index, part)| {
            matches!(part.geometry, PartGeometry::CpuMorph)
                && instance.cpu_geometry[index].is_none()
        });
        if !update_skins && !missing {
            continue;
        }
        let meshes = if let Some(state) = overrides.get(&instance.owner) {
            crate::morph_cpu::bake_cpu_morph(animation, &state.pose.frame).map_err(error)?
        } else {
            let playback = instance
                .playback
                .as_mut()
                .ok_or_else(|| error("missing project playback"))?;
            playback.update_pose(animation, tick)?;
            let frame = &playback
                .sampled
                .as_ref()
                .ok_or_else(|| error("missing project skin pose"))?
                .frame;
            crate::morph_cpu::bake_cpu_morph(animation, frame).map_err(error)?
        };
        if meshes.len() != model.parts.len() {
            return Err(error("morph CPU geometry primitive count mismatch"));
        }
        let bytes: Vec<u64> = meshes
            .iter()
            .map(SceneRenderer::mesh_allocation_bytes)
            .collect();
        let new_total = sum_bytes(&bytes);
        let old_total = sum_bytes(&instance.cpu_geometry_bytes);
        if new_total > remaining_geometry.saturating_add(old_total) {
            return Err(error("browser project geometry budget exceeded"));
        }
        let mut uploaded = Vec::with_capacity(meshes.len());
        for mesh in &meshes {
            uploaded.push(renderer.upload_mesh(device, mesh).map_err(error)?);
        }
        let old_bytes = std::mem::replace(&mut instance.cpu_geometry_bytes, bytes);
        instance.cpu_geometry = uploaded.into_iter().map(Some).collect();
        *remaining_geometry = remaining_geometry
            .saturating_add(sum_bytes(&old_bytes))
            .saturating_sub(new_total);
    }
    Ok(())
}
