//! Textured 9-slice UI image geometry and per-runtime texture cache for the
//! native player. Keys are logical project asset IDs; missing or undecodable
//! textures stay cached as `None` so the player's white texture is used as the
//! existing ring/rect fallback.
use crate::loader::LoadedPlayerProject;
use glam::Vec2;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxy_assets::{AssetId, AssetSourceProvider, SourceStamp};
use voxy_gameplay::{
    MAX_DECAL_TEXTURE_DIMENSION, MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES,
    MAX_DECAL_TEXTURES, SceneUiSnapshot,
};
use voxy_render::{
    ImageAsset, ImageLimits, SceneGeometry, SceneMesh, SceneRenderer, SceneTexture, Sprite,
    SpriteBatch, TextureFilter, TextureSampling,
};

pub(super) struct UiImageBatch {
    pub(super) texture: Option<String>,
    pub(super) mesh: SceneMesh,
}

pub(super) struct UploadedUiImage {
    pub(super) texture: Option<String>,
    pub(super) geometry: SceneGeometry,
}

fn image_limits() -> ImageLimits {
    ImageLimits {
        source_bytes: MAX_DECAL_TEXTURE_SOURCE_BYTES,
        dimension: MAX_DECAL_TEXTURE_DIMENSION,
        pixel_bytes: MAX_DECAL_TEXTURE_PIXEL_BYTES,
    }
}

/// The UI image decode entry point, shared by the texture refresh and tests.
fn decode_ui_image(raw: &[u8]) -> Result<ImageAsset, voxy_render::ImageAssetError> {
    ImageAsset::decode(raw, image_limits())
}

fn image_sampling() -> TextureSampling {
    TextureSampling {
        min_filter: TextureFilter::Linear,
        mag_filter: TextureFilter::Linear,
        mipmap_filter: Some(TextureFilter::Linear),
        ..Default::default()
    }
}

/// Builds one textured batch per visible UI image in snapshot painter order.
/// Each batch contains its clipped 9-slice quads with the element's tint.
pub(super) fn build_ui_image_meshes(
    snapshot: &SceneUiSnapshot,
    viewport: Vec2,
) -> Result<Vec<UiImageBatch>, String> {
    let mut batches = Vec::new();
    for element in &snapshot.elements {
        let Some(image) = element.image.as_ref() else {
            continue;
        };
        if !image.valid() {
            return Err("invalid game.ui-image.v1 descriptor".into());
        }
        let Some(clip) = element.clip else {
            continue;
        };
        let patches = image.patches(element.rect, clip);
        if patches.is_empty() {
            continue;
        }
        let mut batch = SpriteBatch::new(patches.len());
        for patch in patches {
            let mut sprite = Sprite::from_logical_rect(
                Vec2::new(patch.rect[0], patch.rect[1]),
                Vec2::new(patch.rect[2], patch.rect[3]),
                viewport,
                image.tint,
            )
            .map_err(|error| error.to_string())?;
            sprite.uv_min = Vec2::from_array(patch.uv_min);
            sprite.uv_max = Vec2::from_array(patch.uv_max);
            batch.push(sprite).map_err(|error| error.to_string())?;
        }
        batches.push(UiImageBatch {
            texture: Some(image.texture.clone()),
            mesh: batch.mesh().map_err(|error| error.to_string())?,
        });
    }
    Ok(batches)
}

pub(super) fn upload_ui_images(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    snapshot: &SceneUiSnapshot,
    viewport: Vec2,
) -> Result<Vec<UploadedUiImage>, String> {
    let batches = build_ui_image_meshes(snapshot, viewport)?;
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

pub(super) fn ui_image_texture_keys(snapshot: &SceneUiSnapshot) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for element in &snapshot.elements {
        if let Some(image) = element.image.as_ref()
            && image.valid()
        {
            keys.insert(image.texture.clone());
        }
    }
    keys
}

/// Every particle texture key referenced by the live particle system.
///
/// Textured particle billboards share the UI image texture cache (decode
/// limits, decoded-byte budget, source-stamp caching and white fallback).
pub(super) fn particle_texture_keys(particles: &voxy_gameplay::ParticleSystem) -> BTreeSet<String> {
    particles
        .particle_texture_keys()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn mip_chain_bytes(width: u32, height: u32) -> u64 {
    let (mut width, mut height) = (u64::from(width), u64::from(height));
    let mut bytes = 0_u64;
    loop {
        bytes = bytes.saturating_add(width.saturating_mul(height).saturating_mul(4));
        if width <= 1 && height <= 1 {
            return bytes;
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StampState {
    #[default]
    Missing,
    Present(SourceStamp),
    Unreadable,
}

fn source_stamp_state(provider: &AssetSourceProvider, id: &AssetId, limit: usize) -> StampState {
    match provider.source_stamp(id, limit) {
        Ok(Some(stamp)) => StampState::Present(stamp),
        Ok(None) => StampState::Missing,
        Err(_) => StampState::Unreadable,
    }
}

#[derive(Debug, Clone)]
struct CachedImageTexture {
    source: String,
    #[allow(dead_code)]
    fingerprint: Option<[u8; 32]>,
    stamp: StampState,
    bytes: u64,
    texture: Option<Arc<SceneTexture>>,
}

/// Per-runtime UI image texture cache mirroring the native decal cache:
/// unreferenced entries are evicted, changed source stamps reload, and
/// missing/invalid images stay cached as `None` for the white fallback without
/// being retried every frame. Count and uploaded RGBA8 mip-chain byte budgets
/// are enforced per snapshot.
#[derive(Debug, Default)]
pub(super) struct UiImageTextures {
    entries: BTreeMap<String, CachedImageTexture>,
    /// Test override; production uses `MAX_DECAL_TEXTURE_PIXEL_BYTES`.
    byte_budget: Option<u64>,
    #[cfg_attr(not(test), allow(dead_code))]
    fingerprint_calls: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    read_calls: u64,
}

impl UiImageTextures {
    pub(super) fn refresh_keys(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &LoadedPlayerProject,
        keys: &BTreeSet<String>,
    ) -> Result<(), String> {
        if keys.len() > MAX_DECAL_TEXTURES {
            return Err("UI image texture count budget exceeded".into());
        }
        if keys.is_empty() {
            self.entries.clear();
            return Ok(());
        }
        let budget = self.byte_budget.unwrap_or(MAX_DECAL_TEXTURE_PIXEL_BYTES);
        let mut next = BTreeMap::new();
        let mut decoded_bytes = 0_u64;
        for key in keys {
            let Some(source) = project.assets.source(&AssetId(key.clone())) else {
                continue;
            };
            let source_id = source.observation_id();
            let stamp = source_stamp_state(
                &project.provider,
                &source_id,
                MAX_DECAL_TEXTURE_SOURCE_BYTES,
            );
            if let Some(previous) = self.entries.get(key)
                && previous.source == source.as_str()
                && previous.stamp == stamp
            {
                decoded_bytes = decoded_bytes.saturating_add(previous.bytes);
                if decoded_bytes > budget {
                    return Err("UI image texture byte budget exceeded".into());
                }
                next.insert(key.clone(), previous.clone());
                continue;
            }
            let fingerprint = if matches!(stamp, StampState::Present(_)) {
                self.fingerprint_calls += 1;
                project
                    .provider
                    .fingerprint(&source_id, MAX_DECAL_TEXTURE_SOURCE_BYTES)
                    .ok()
            } else {
                None
            };
            let mut texture = None;
            let mut bytes = 0_u64;
            if matches!(stamp, StampState::Present(_))
                && fingerprint.is_some()
                && let Ok(raw) = {
                    self.read_calls += 1;
                    project
                        .provider
                        .read(&source_id, MAX_DECAL_TEXTURE_SOURCE_BYTES)
                }
                && let Ok(image) = decode_ui_image(&raw)
            {
                bytes = mip_chain_bytes(image.width(), image.height());
                decoded_bytes = decoded_bytes.saturating_add(bytes);
                if decoded_bytes > budget {
                    return Err("UI image texture byte budget exceeded".into());
                }
                let uploaded = renderer
                    .upload_image_mips(device, queue, &image.mip_chain(), image_sampling())
                    .map_err(|error| error.to_string())?;
                texture = Some(Arc::new(uploaded));
            }
            next.insert(
                key.clone(),
                CachedImageTexture {
                    source: source.as_str().to_owned(),
                    fingerprint,
                    stamp,
                    bytes,
                    texture,
                },
            );
        }
        self.entries = next;
        Ok(())
    }

    fn uploaded(&self, key: &str) -> Option<&SceneTexture> {
        self.entries
            .get(key)
            .and_then(|entry| entry.texture.as_deref())
    }

    pub(super) fn texture<'a>(
        &'a self,
        key: Option<&str>,
        fallback: &'a SceneTexture,
    ) -> &'a SceneTexture {
        key.and_then(|key| self.uploaded(key)).unwrap_or(fallback)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::UiTextAlign;

    fn image_element(
        owner: voxy_scene::NodeId,
        rect: [f32; 4],
        texture: &str,
        borders: [f32; 4],
    ) -> voxy_gameplay::UiElementSnapshot {
        let mut element = super::super::overlay_line(
            owner,
            rect,
            String::new(),
            12.0,
            [0.2, 0.3, 0.4, 1.0],
            UiTextAlign::Start,
        );
        let image = element.image.insert(Default::default());
        image.texture = texture.into();
        image.borders = borders;
        image.tint = [0.8, 0.6, 0.4, 0.5];
        element
    }

    #[test]
    fn native_ui_image_meshes_preserve_painter_order_tint_and_clipping() -> Result<(), String> {
        let mut scene = voxy_scene::SceneGraph::new(2);
        let first = scene
            .spawn(None, voxy_scene::Transform::default())
            .map_err(|error| error.to_string())?;
        let second = scene
            .spawn(None, voxy_scene::Transform::default())
            .map_err(|error| error.to_string())?;
        let mut a = image_element(first, [0.0, 0.0, 100.0, 100.0], "ui/panel", [10.0; 4]);
        a.clip = Some([5.0, 5.0, 90.0, 90.0]);
        let b = image_element(second, [0.0, 0.0, 50.0, 50.0], "ui/icon", [0.0; 4]);
        let snapshot = SceneUiSnapshot {
            viewport: [100.0, 100.0],
            elements: vec![a, b],
        };
        assert_eq!(
            ui_image_texture_keys(&snapshot)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["ui/icon".to_owned(), "ui/panel".to_owned()]
        );
        let batches = build_ui_image_meshes(&snapshot, Vec2::new(100.0, 100.0))?;
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].texture.as_deref(), Some("ui/panel"));
        assert_eq!(batches[1].texture.as_deref(), Some("ui/icon"));
        assert_eq!(batches[0].mesh.vertices().len(), 9 * 4);
        assert_eq!(batches[0].mesh.indices().len(), 9 * 6);
        assert_eq!(batches[1].mesh.vertices().len(), 4);
        for vertex in batches[0].mesh.vertices() {
            assert_eq!(vertex.color, [0.8, 0.6, 0.4, 0.5]);
            let x = (vertex.position[0] + 1.0) * 50.0;
            let y = (1.0 - vertex.position[1]) * 50.0;
            assert!((5.0 - 0.01..=95.0 + 0.01).contains(&x), "{x}");
            assert!((5.0 - 0.01..=95.0 + 0.01).contains(&y), "{y}");
            assert!(vertex.uv.iter().all(|uv| (0.0..=1.0).contains(uv)));
        }
        let min_uv = batches[0]
            .mesh
            .vertices()
            .iter()
            .flat_map(|vertex| vertex.uv)
            .fold(f32::INFINITY, f32::min);
        let max_uv = batches[0]
            .mesh
            .vertices()
            .iter()
            .flat_map(|vertex| vertex.uv)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(min_uv > 0.0 && max_uv < 1.0, "{min_uv}..{max_uv}");

        let mut invalid = snapshot.clone();
        invalid.elements[0].image.as_mut().unwrap().texture.clear();
        assert!(build_ui_image_meshes(&invalid, Vec2::new(100.0, 100.0)).is_err());
        Ok(())
    }

    #[test]
    fn native_ui_image_meshes_consume_aspect_fit_patches() -> Result<(), String> {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene
            .spawn(None, voxy_scene::Transform::default())
            .map_err(|error| error.to_string())?;
        let mut element = image_element(owner, [0.0, 0.0, 100.0, 100.0], "ui/video", [0.0; 4]);
        element.clip = Some([0.0, 0.0, 100.0, 100.0]);
        let image = element.image.as_mut().unwrap();
        image.mode = voxy_gameplay::UiImageMode::Simple;
        image.aspect_fit = Some(voxy_gameplay::UiImageAspectFit::FitInside);
        image.source_size = Some([200.0, 100.0]);
        let snapshot = SceneUiSnapshot {
            viewport: [100.0, 100.0],
            elements: vec![element],
        };

        // FitInside letterboxes the 2:1 source in the 100x100 target: the
        // native mesh consumes the shared patches and spans y 25..75.
        let batches = build_ui_image_meshes(&snapshot, Vec2::new(100.0, 100.0))?;
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture.as_deref(), Some("ui/video"));
        assert_eq!(batches[0].mesh.vertices().len(), 4);
        for vertex in batches[0].mesh.vertices() {
            let x = (vertex.position[0] + 1.0) * 50.0;
            let y = (1.0 - vertex.position[1]) * 50.0;
            assert!((0.0..=100.0).contains(&x), "{x}");
            assert!((25.0 - 0.01..=75.0 + 0.01).contains(&y), "{y}");
        }

        // FitOutside crops the UVs to the target through the same patch path.
        let mut outside = snapshot.clone();
        outside.elements[0].image.as_mut().unwrap().aspect_fit =
            Some(voxy_gameplay::UiImageAspectFit::FitOutside);
        let batches = build_ui_image_meshes(&outside, Vec2::new(100.0, 100.0))?;
        let mesh = &batches[0].mesh;
        let min_u = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.uv[0])
            .fold(f32::INFINITY, f32::min);
        let max_u = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.uv[0])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((min_u - 0.25).abs() < 1e-4, "{min_u}");
        assert!((max_u - 0.75).abs() < 1e-4, "{max_u}");
        Ok(())
    }

    #[test]
    fn missing_particle_texture_keys_stay_on_the_white_fallback() {
        let mut textures = UiImageTextures::default();
        assert!(textures.uploaded("fx/missing").is_none());
        // Missing or undecodable sources are cached as an entry whose
        // texture is `None`. `texture()` then selects the caller's white
        // fallback, so a textured particle batch quoting this key renders the
        // legacy white quad with the same scale/tint/rotation.
        textures.entries.insert(
            "fx/missing".to_owned(),
            CachedImageTexture {
                source: "fx/missing".to_owned(),
                fingerprint: None,
                stamp: StampState::Missing,
                bytes: 0,
                texture: None,
            },
        );
        assert!(textures.uploaded("fx/missing").is_none());
        assert!(textures.uploaded("fx/other").is_none());
        // Trail texture keys resolve through the same cache and fall back to
        // white when their asset is missing or undecodable as well.
        textures.entries.insert(
            "fx/trail".to_owned(),
            CachedImageTexture {
                source: "fx/trail".to_owned(),
                fingerprint: None,
                stamp: StampState::Missing,
                bytes: 0,
                texture: None,
            },
        );
        assert!(textures.uploaded("fx/trail").is_none());
    }

    #[test]
    fn native_ui_image_keys_and_meshes_follow_a_runtime_sprite_swap() -> Result<(), String> {
        let mut scene = voxy_scene::SceneGraph::new(4);
        for (name, texture) in [("normal", "ui/atlas"), ("hover", "ui/other")] {
            let node = scene
                .spawn(None, voxy_scene::Transform::default())
                .map_err(|error| error.to_string())?;
            scene
                .insert_component(
                    node,
                    voxy_gameplay::UiSpriteElement {
                        name: name.into(),
                        texture: texture.into(),
                        uv_min: [0.0; 2],
                        uv_max: [1.0; 2],
                        borders: [0.0; 4],
                        source_size: None,
                        pixels_per_unit: None,
                    },
                )
                .map_err(|error| error.to_string())?;
        }
        let owner = scene
            .spawn(None, voxy_scene::Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: Some("play".into()),
                    text: None,
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    ..Default::default()
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiSpriteTransition {
                    normal: "normal".into(),
                    hover: Some("hover".into()),
                    pressed: None,
                    disabled: None,
                },
            )
            .map_err(|error| error.to_string())?;
        let mut ui = voxy_gameplay::SceneUiRuntime::new(4);
        ui.refresh(&scene, [100.0; 2])
            .map_err(|error| error.to_string())?;
        assert_eq!(
            ui_image_texture_keys(ui.snapshot().unwrap())
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["ui/atlas".to_owned()]
        );
        ui.pointer_move(Some([50.0; 2]));
        let snapshot = ui.snapshot().unwrap();
        assert_eq!(
            ui_image_texture_keys(snapshot)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["ui/other".to_owned()]
        );
        let batches = build_ui_image_meshes(snapshot, Vec2::new(100.0, 100.0))?;
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture.as_deref(), Some("ui/other"));
        Ok(())
    }

    #[test]
    fn native_video_sheet_runtime_texture_is_preloaded_from_the_snapshot() -> Result<(), String> {
        let mut scene = voxy_scene::SceneGraph::new(2);
        let owner = scene
            .spawn(None, voxy_scene::Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    ..Default::default()
                },
            )
            .map_err(|error| error.to_string())?;
        let video: voxy_gameplay::VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames_per_second": 10.0,
            "autoplay": true,
            "sheet": {"texture": "ui/atlas", "columns": 2, "rows": 2, "frame_count": 4}
        }))
        .map_err(|error| error.to_string())?;
        scene
            .insert_component(owner, video)
            .map_err(|error| error.to_string())?;
        let mut video = voxy_gameplay::SceneVideoRuntime::build(&mut scene, 4)
            .map_err(|error| error.to_string())?;
        video
            .step(&mut scene, 0.1)
            .map_err(|error| error.to_string())?;
        let mut ui = voxy_gameplay::SceneUiRuntime::new(4);
        ui.refresh(&scene, [100.0; 2])
            .map_err(|error| error.to_string())?;
        let snapshot = ui.snapshot().unwrap();
        let image = snapshot.elements[0].image.as_ref().unwrap();
        assert_eq!(image.texture, "ui/atlas");
        assert_eq!((image.uv_min, image.uv_max), ([0.5, 0.0], [1.0, 0.5]));
        assert_eq!(
            ui_image_texture_keys(snapshot)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["ui/atlas".to_owned()]
        );
        Ok(())
    }

    /// 3-frame 2x2 GIF: solid red, green, blue, 5 cs per frame. Its auto grid
    /// is columns = ceil(sqrt(3)) = 2, rows = ceil(3 / 2) = 2 -> 4x4 atlas.
    fn gif_clip() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut bytes, 2, 2, &[]).unwrap();
            for color in [[255_u8, 0, 0], [0, 255, 0], [0, 0, 255]] {
                let mut pixels = [color[0], color[1], color[2], 255].repeat(4);
                let mut frame = gif::Frame::from_rgba(2, 2, &mut pixels);
                frame.delay = 5;
                encoder.write_frame(&frame).unwrap();
            }
        }
        bytes
    }

    #[test]
    fn native_video_sheet_samples_the_gif_atlas_grid() -> Result<(), String> {
        let atlas = decode_ui_image(&gif_clip()).map_err(|error| error.to_string())?;
        let info = atlas.gif().expect("GIF atlas metadata").clone();
        assert_eq!((atlas.width(), atlas.height()), (4, 4));
        assert_eq!((info.frame_count, info.columns, info.rows), (3, 2, 2));
        assert_eq!((info.frame_width, info.frame_height), (2, 2));
        assert_eq!(info.delays_cs, vec![5, 5, 5]);
        assert_eq!(info.average_frames_per_second(), Some(20.0));

        let mut scene = voxy_scene::SceneGraph::new(2);
        let owner = scene
            .spawn(None, voxy_scene::Transform::default())
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiElement {
                    origin: [0.0; 2],
                    size: [0.5; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .map_err(|error| error.to_string())?;
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    ..Default::default()
                },
            )
            .map_err(|error| error.to_string())?;
        let video: voxy_gameplay::VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames_per_second": 20.0,
            "autoplay": true,
            "aspect_ratio": "fit_inside",
            "source_size": [info.frame_width as f32, info.frame_height as f32],
            "sheet": {
                "texture": "ui/clip.gif",
                "columns": info.columns,
                "rows": info.rows,
                "frame_count": info.frame_count,
            }
        }))
        .map_err(|error| error.to_string())?;
        scene
            .insert_component(owner, video)
            .map_err(|error| error.to_string())?;
        let mut video = voxy_gameplay::SceneVideoRuntime::build(&mut scene, 4)
            .map_err(|error| error.to_string())?;
        video
            .step(&mut scene, 0.05)
            .map_err(|error| error.to_string())?;
        let mut ui = voxy_gameplay::SceneUiRuntime::new(4);
        ui.refresh(&scene, [100.0; 2])
            .map_err(|error| error.to_string())?;
        let snapshot = ui.snapshot().unwrap();
        let image = snapshot.elements[0].image.as_ref().unwrap();
        assert_eq!(image.texture, "ui/clip.gif");
        assert_eq!((image.uv_min, image.uv_max), ([0.5, 0.0], [1.0, 0.5]));
        assert_eq!(image.source_size, Some([2.0, 2.0]));
        // Sampling the atlas at the centre of the UV-selected cell picks
        // frame 1, which is solid green.
        let x = (((image.uv_min[0] + image.uv_max[0]) * 0.5 * atlas.width() as f32) as u32)
            .min(atlas.width() - 1);
        let y = (((image.uv_min[1] + image.uv_max[1]) * 0.5 * atlas.height() as f32) as u32)
            .min(atlas.height() - 1);
        let offset = ((y * atlas.width() + x) * 4) as usize;
        assert_eq!(&atlas.rgba()[offset..offset + 4], &[0, 255, 0, 255]);
        assert_eq!(
            ui_image_texture_keys(snapshot)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["ui/clip.gif".to_owned()]
        );
        Ok(())
    }
}
