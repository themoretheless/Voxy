//! Browser decal texture resolution and scene-to-quad adaptation.
use super::error;
use crate::decal_cpu;
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use voxy_assets::{AssetId, AssetLocations, ResourcePackage};
use voxy_gameplay::{
    Decal3D, MAX_DECAL_TEXTURE_DIMENSION, MAX_DECAL_TEXTURE_PIXEL_BYTES,
    MAX_DECAL_TEXTURE_SOURCE_BYTES, MAX_DECAL_TEXTURES, SceneDecals, TriggerDecal3D,
};
use voxy_render::{
    ImageAsset, ImageLimits, SceneRenderer, SceneTexture, TextureFilter, TextureSampling,
};
use wasm_bindgen::JsValue;

fn decal_image_limits() -> ImageLimits {
    ImageLimits {
        source_bytes: MAX_DECAL_TEXTURE_SOURCE_BYTES,
        dimension: MAX_DECAL_TEXTURE_DIMENSION,
        pixel_bytes: MAX_DECAL_TEXTURE_PIXEL_BYTES,
    }
}

fn decal_texture_sampling() -> TextureSampling {
    TextureSampling {
        min_filter: TextureFilter::Linear,
        mag_filter: TextureFilter::Linear,
        mipmap_filter: Some(TextureFilter::Linear),
        ..Default::default()
    }
}

fn texture_keys(graph: &voxy_scene::SceneGraph) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for (_, decal) in graph.components::<Decal3D>() {
        if let Some(texture) = &decal.texture {
            keys.insert(texture.clone());
        }
    }
    for (_, trigger) in graph.components::<TriggerDecal3D>() {
        if let Some(texture) = &trigger.decal.texture {
            keys.insert(texture.clone());
        }
    }
    keys
}

/// Builds far-to-near ordered decal groups. Adjacent quads with the same
/// texture key merge; untextured decals form one white-fallback group.
pub(super) fn build_meshes(
    graph: &voxy_scene::SceneGraph,
    decals: &SceneDecals,
    eye: Option<Vec3>,
) -> Result<Vec<decal_cpu::DecalMeshGroup>, JsValue> {
    let mut quads = Vec::new();
    for owner in decals.owners() {
        let Some(decal) = graph.component::<Decal3D>(owner).map_err(error)? else {
            continue;
        };
        if !decal.valid() {
            return Err(error("invalid game.decal-3d.v1 descriptor"));
        }
        let alpha = decals.alpha(owner);
        if alpha <= 0.0 {
            continue;
        }
        let world = graph.world_matrix(owner).map_err(error)?;
        let mut vertices = [voxy_render::SceneVertex {
            position: [0.0; 3],
            uv: [0.0; 2],
            color: [0.0; 4],
        }; 4];
        for (vertex, (x, y)) in
            vertices
                .iter_mut()
                .zip([(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)])
        {
            *vertex = voxy_render::SceneVertex {
                position: world
                    .transform_point3(Vec3::new(x * decal.size[0], y * decal.size[1], 0.001))
                    .to_array(),
                uv: [x + 0.5, 0.5 - y],
                color: [
                    decal.color[0],
                    decal.color[1],
                    decal.color[2],
                    decal.color[3] * alpha,
                ],
            };
        }
        quads.push(decal_cpu::DecalQuad {
            texture: decal.texture.clone(),
            origin: world.w_axis.truncate(),
            normal: world
                .transform_vector3(Vec3::Z)
                .normalize_or_zero()
                .to_array(),
            vertices,
        });
    }
    decal_cpu::build_meshes(quads, eye).map_err(error)
}

/// Immutable per-scene decal texture table. The packaged project is immutable,
/// so missing/undecodable/over-limit textures simply stay absent and draw with
/// the white fallback; a new scene or rebuilt graphics object resolves them
/// again and releases the previous table. Count and uploaded RGBA8 mip-chain
/// byte budgets match the editor/native budgets.
#[derive(Debug)]
pub(super) struct DecalGraphics {
    textures: BTreeMap<String, Rc<SceneTexture>>,
}

impl DecalGraphics {
    pub(super) fn build(
        package: &ResourcePackage,
        assets: &AssetLocations,
        graph: &voxy_scene::SceneGraph,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Self, JsValue> {
        let keys = texture_keys(graph);
        if keys.len() > MAX_DECAL_TEXTURES {
            return Err(error("decal texture count budget exceeded"));
        }
        let mut textures = BTreeMap::new();
        let mut decoded_bytes = 0u64;
        for key in keys {
            let Some(source) = assets.source(&AssetId(key.clone())) else {
                continue;
            };
            let Ok(raw) = package.read(&source.observation_id(), MAX_DECAL_TEXTURE_SOURCE_BYTES)
            else {
                continue;
            };
            let Ok(image) = ImageAsset::decode(&raw, decal_image_limits()) else {
                continue;
            };
            decoded_bytes = decal_cpu::charge_decal_bytes(
                decoded_bytes,
                decal_cpu::decal_mip_chain_bytes(image.width(), image.height()),
                MAX_DECAL_TEXTURE_PIXEL_BYTES,
            )
            .map_err(error)?;
            let texture = renderer
                .upload_image_mips(device, queue, &image.mip_chain(), decal_texture_sampling())
                .map_err(error)?;
            textures.insert(key, Rc::new(texture));
        }
        Ok(Self { textures })
    }

    pub(super) fn texture<'a>(
        &'a self,
        key: Option<&str>,
        fallback: &'a SceneTexture,
    ) -> &'a SceneTexture {
        key.and_then(|key| self.textures.get(key))
            .map_or(fallback, Rc::as_ref)
    }
}
