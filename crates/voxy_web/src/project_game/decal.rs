//! Browser decal texture resolution.
use super::error;
use std::collections::BTreeMap;
use std::rc::Rc;
use voxy_assets::{AssetId, AssetLocations, ResourcePackage};
use voxy_gameplay::{
    MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES, MAX_DECAL_TEXTURES,
};
use voxy_presentation::{
    charge_image_bytes, decal_texture_keys, image_mip_chain_bytes, overlay_image_limits,
    overlay_image_sampling,
};
use voxy_render::{ImageAsset, SceneRenderer, SceneTexture};
use wasm_bindgen::JsValue;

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
        let keys = decal_texture_keys(graph);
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
            let Ok(image) = ImageAsset::decode(&raw, overlay_image_limits()) else {
                continue;
            };
            decoded_bytes = charge_image_bytes(
                decoded_bytes,
                image_mip_chain_bytes(image.width(), image.height()),
                MAX_DECAL_TEXTURE_PIXEL_BYTES,
            )
            .map_err(error)?;
            let texture = renderer
                .upload_image_mips(device, queue, &image.mip_chain(), overlay_image_sampling())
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
