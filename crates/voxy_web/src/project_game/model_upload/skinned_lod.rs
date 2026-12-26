//! Per-frame CPU/GPU skinned preparation and certified skinned LOD selection.
//!
//! WebGPU uses `SceneSkinner::create_lod_level` index variants sharing the base
//! instance streams; WebGL/CPU fallback bakes base and selected level geometry
//! through `SkinnedMesh`/`PreparedSkinnedLod` and enforces the same geometry
//! budget. Static LOD selection lives in `lod.rs`.
use super::super::{
    ClipOverride, GEOMETRY_BYTES, LodObservation, PartGeometry, ProjectInstance, ProjectModel,
    error,
};
use super::lod::{MODEL_LOD_POLICY, ProjectLod};
use glam::{Mat4, Vec3};
use std::collections::BTreeMap;
use voxy_assets::AssetId;
use voxy_render::{SceneCamera, SceneMesh, SceneRenderer, SceneSkinner, SkinnedMesh};
use voxy_scene::NodeId;
use wasm_bindgen::JsValue;

fn material_coordinates(mesh: &SkinnedMesh, baked: SceneMesh) -> Result<SceneMesh, JsValue> {
    let coordinates = mesh
        .vertices()
        .iter()
        .map(|vertex| vertex.position)
        .collect();
    baked.with_material_coordinates(coordinates).map_err(error)
}

fn bake_cpu_mesh(
    mesh: &SkinnedMesh,
    joints: &[Mat4],
    color: [f32; 4],
) -> Result<SceneMesh, JsValue> {
    let baked = mesh
        .posed_scene_mesh(joints, Mat4::IDENTITY, color)
        .map_err(error)?;
    material_coordinates(mesh, baked)
}

fn clear_gpu_levels(state: &mut super::super::SkinnedLodInstance, remaining: &mut u64) {
    let bytes: u64 = std::mem::take(&mut state.gpu_levels)
        .into_values()
        .map(|level| level.index_allocation_bytes())
        .sum();
    *remaining = remaining.saturating_add(bytes);
}

fn clear_cpu_levels(state: &mut super::super::SkinnedLodInstance, remaining: &mut u64) {
    let bytes: u64 = std::mem::take(&mut state.cpu_levels)
        .into_values()
        .map(|(_, bytes)| bytes)
        .sum();
    *remaining = remaining.saturating_add(bytes);
}

fn clear_all_levels(state: &mut super::super::SkinnedLodInstance, remaining: &mut u64) {
    clear_gpu_levels(state, remaining);
    clear_cpu_levels(state, remaining);
}

fn level_errors(
    prepared: &voxy_render::PreparedSkinnedLod,
    camera: Option<SceneCamera>,
    viewport: [u32; 2],
) -> Vec<f64> {
    let Some(camera) = camera else {
        return Vec::new();
    };
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for position in prepared.positions() {
        let point = Vec3::from_array(*position);
        min = min.min(point);
        max = max.max(point);
    }
    let Ok(bounds) = camera.lod_bounds(Mat4::IDENTITY, min, max) else {
        return Vec::new();
    };
    let Ok(Some(pixels)) = camera.lod_pixel_scale(bounds.view_min, bounds.view_max, viewport)
    else {
        return Vec::new();
    };
    prepared
        .levels()
        .iter()
        .map(|level| level.object_error * bounds.error_scale * pixels)
        .collect()
}

/// Updates CPU skinned base geometry and selects/streams certified skinned LOD
/// levels for the single browser primary camera. No-op for static/GPU-only
/// models without skinned LOD.
#[expect(
    clippy::too_many_arguments,
    reason = "browser skinned prepass joins pose, camera, skinner and geometry budget"
)]
#[expect(
    clippy::too_many_lines,
    reason = "CPU base baking, skinned LOD selection, eviction and staging run in one pass"
)]
pub(crate) fn prepare_skinned_lod(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    models: &BTreeMap<AssetId, ProjectModel>,
    instances: &mut [ProjectInstance],
    worlds: &[Option<Mat4>],
    overrides: &BTreeMap<NodeId, ClipOverride>,
    tick: u64,
    update_skins: bool,
    skinner: Option<&SceneSkinner>,
    observations: &mut BTreeMap<NodeId, LodObservation>,
    remaining_geometry: &mut u64,
    camera: Option<SceneCamera>,
    viewport: [u32; 2],
) -> Result<(), JsValue> {
    for (slot, instance) in instances.iter_mut().enumerate() {
        if instance.part.is_some() {
            continue;
        }
        let Some(model) = models.get(&instance.asset) else {
            continue;
        };
        let Some(animation) = model.animation.as_ref() else {
            continue;
        };
        let has_cpu_parts = model
            .parts
            .iter()
            .any(|part| matches!(part.geometry, PartGeometry::CpuSkin { .. }));
        let skinned_lod = matches!(model.lod, Some(ProjectLod::Skinned { .. }));
        if !has_cpu_parts && !skinned_lod {
            continue;
        }
        let owner = instance.owner;
        let Some(world) = worlds.get(slot).copied().flatten() else {
            if let Some(state) = instance.skinned_lod.as_mut() {
                clear_all_levels(state, remaining_geometry);
                state.prepared = None;
                state.selected = None;
            }
            observations.remove(&owner);
            continue;
        };
        let override_pose = overrides.get(&owner).map(|state| &state.pose);
        if override_pose.is_none() {
            let playback = instance
                .playback
                .as_mut()
                .ok_or_else(|| error("missing project playback"))?;
            playback.update_pose(animation, tick)?;
        }
        let pose = override_pose
            .or_else(|| {
                instance
                    .playback
                    .as_ref()
                    .and_then(|playback| playback.sampled.as_ref())
            })
            .ok_or_else(|| error("missing project skin pose"))?;
        let joints = pose.joints.clone();
        let weights = pose.weights.first().cloned().unwrap_or_default();
        if has_cpu_parts {
            for (index, part) in model.parts.iter().enumerate() {
                let PartGeometry::CpuSkin { mesh, color } = &part.geometry else {
                    continue;
                };
                if !update_skins && instance.cpu_geometry[index].is_some() {
                    continue;
                }
                let baked = bake_cpu_mesh(mesh, &joints, *color)?;
                let bytes = SceneRenderer::mesh_allocation_bytes(&baked);
                let old = instance.cpu_geometry_bytes[index];
                if bytes > remaining_geometry.saturating_add(old) {
                    return Err(error("browser project geometry budget exceeded"));
                }
                let uploaded = renderer.upload_mesh(device, &baked).map_err(error)?;
                instance.cpu_geometry[index] = Some(uploaded);
                instance.cpu_geometry_bytes[index] = bytes;
                *remaining_geometry = remaining_geometry.saturating_add(old).saturating_sub(bytes);
            }
        }
        let Some(ProjectLod::Skinned { source, color }) = model.lod.as_ref() else {
            continue;
        };
        let (playback, skinned) = (&instance.playback, &mut instance.skinned_lod);
        let Some(state) = skinned.as_mut() else {
            continue;
        };
        let gpu_base = playback
            .as_ref()
            .and_then(|playback| playback.skins.first())
            .and_then(Option::as_ref);
        let needs_prepare = state.prepared.as_ref().is_none_or(|prepared| {
            prepared.model() != world
                || prepared.joints() != joints.as_slice()
                || prepared.weights() != weights.as_slice()
        });
        if needs_prepare {
            clear_cpu_levels(state, remaining_geometry);
            match source.prepare_morph(&joints, world, &weights) {
                Ok(prepared) => state.prepared = Some(prepared),
                Err(_) => {
                    clear_all_levels(state, remaining_geometry);
                    state.prepared = None;
                    state.selected = Some(0);
                    observations.insert(
                        owner,
                        LodObservation {
                            desired: 0,
                            level_errors_px: Vec::new(),
                        },
                    );
                    continue;
                }
            }
        }
        let errors = level_errors(
            state.prepared.as_ref().expect("prepared skinned LOD"),
            camera,
            viewport,
        );
        let desired = match (camera, state.prepared.as_ref()) {
            (Some(camera), Some(prepared)) => prepared
                .select_for_camera(camera, viewport, MODEL_LOD_POLICY, state.selected)
                .unwrap_or(0),
            _ => 0,
        };
        observations.insert(
            owner,
            LodObservation {
                desired,
                level_errors_px: errors,
            },
        );
        let selected = if desired == 0 {
            clear_all_levels(state, remaining_geometry);
            0
        } else if state.gpu_levels.contains_key(&desired) || state.cpu_levels.contains_key(&desired)
        {
            let mut refund = 0_u64;
            state.gpu_levels.retain(|level, geometry| {
                if *level == desired {
                    true
                } else {
                    refund += geometry.index_allocation_bytes();
                    false
                }
            });
            state.cpu_levels.retain(|level, (_, bytes)| {
                if *level == desired {
                    true
                } else {
                    refund += *bytes;
                    false
                }
            });
            *remaining_geometry = remaining_geometry.saturating_add(refund);
            desired
        } else {
            clear_all_levels(state, remaining_geometry);
            let gpu_path = matches!(
                model.parts.first().map(|part| &part.geometry),
                Some(PartGeometry::Skin { .. })
            );
            if gpu_path {
                if let (Some(skinner), Some(base)) = (skinner, gpu_base)
                    && let Ok(level) = skinner.create_lod_level(
                        base,
                        source,
                        desired,
                        GEOMETRY_BYTES.saturating_sub(*remaining_geometry),
                        GEOMETRY_BYTES,
                    )
                {
                    let bytes = level.index_allocation_bytes();
                    if bytes <= *remaining_geometry {
                        *remaining_geometry -= bytes;
                        state.gpu_levels.insert(desired, level);
                        desired
                    } else {
                        0
                    }
                } else {
                    0
                }
            } else {
                let staged = source
                    .prepare_morph(&joints, Mat4::IDENTITY, &weights)
                    .ok()
                    .and_then(|local| local.posed_scene_mesh(desired, *color).ok())
                    .and_then(|baked| material_coordinates(source.mesh(), baked).ok());
                if let Some(baked) = staged {
                    let bytes = SceneRenderer::mesh_allocation_bytes(&baked);
                    if bytes <= *remaining_geometry {
                        match renderer.upload_mesh(device, &baked) {
                            Ok(geometry) => {
                                *remaining_geometry -= bytes;
                                state.cpu_levels.insert(desired, (geometry, bytes));
                                desired
                            }
                            Err(_) => 0,
                        }
                    } else {
                        0
                    }
                } else {
                    0
                }
            }
        };
        state.selected = Some(selected);
    }
    Ok(())
}
