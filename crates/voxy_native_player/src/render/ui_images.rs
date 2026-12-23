//! Uploads of textured 9-slice UI images and the project side of the shared
//! texture cache.
use crate::loader::LoadedPlayerProject;
use glam::Vec2;
use std::collections::BTreeSet;
use voxy_assets::AssetId;
use voxy_gameplay::SceneUiSnapshot;
use voxy_presentation::{TextureCache, ui_image_batches};
use voxy_render::{SceneGeometry, SceneRenderer};

pub(super) struct UploadedUiImage {
    pub(super) texture: Option<String>,
    pub(super) geometry: SceneGeometry,
}

pub(super) fn upload_ui_images(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    snapshot: &SceneUiSnapshot,
    viewport: Vec2,
) -> Result<Vec<UploadedUiImage>, String> {
    let batches = ui_image_batches(snapshot, viewport).map_err(|error| error.to_string())?;
    let mut uploaded = Vec::with_capacity(batches.len());
    for batch in batches {
        let geometry = renderer
            .upload_mesh(device, &batch.mesh)
            .map_err(|error| error.to_string())?;
        uploaded.push(UploadedUiImage {
            texture: batch.texture,
            geometry,
        });
    }
    Ok(uploaded)
}

/// Loads the images `keys` name through the asset list of the project.
pub(super) fn refresh_textures(
    textures: &mut TextureCache,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    project: &LoadedPlayerProject,
    keys: &BTreeSet<String>,
) -> Result<(), String> {
    textures
        .refresh(renderer, device, queue, &project.provider, keys, |key| {
            project.assets.source(&AssetId(key.to_owned())).cloned()
        })
        .map(|_| ())
        .map_err(|error| error.to_string())
}
