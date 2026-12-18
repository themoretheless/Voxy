//! Bounded per-project texture cache for UI raster images in the editor.
//! Keys are resolved through the project asset manifest (or a direct project
//! path when no manifest exists); missing, undecodable or over-limit images
//! stay cached as `None` so the existing white fallback renders the 9-slice
//! geometry without retrying every poll.
use crate::EditorError;
use crate::prefab_authoring::AuthoringProject;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxy_assets::{AssetId, AssetLocations, AssetSourceProvider, SourcePath, SourceStamp};
use voxy_gameplay::{
    MAX_DECAL_TEXTURE_DIMENSION, MAX_DECAL_TEXTURE_PIXEL_BYTES, MAX_DECAL_TEXTURE_SOURCE_BYTES,
    MAX_DECAL_TEXTURES, SceneUiSnapshot,
};
use voxy_render::{
    ImageAsset, ImageLimits, SceneRenderer, SceneTexture, TextureFilter, TextureSampling,
};

thread_local! {
    /// Latest published UI image textures for the editor's main thread, so the
    /// runtime-frame overlay path (`upload_on`, which has no project/cache
    /// argument) can still bind the same textures as the main UI publication.
    static LIVE_IMAGE_TEXTURES: RefCell<BTreeMap<String, Arc<SceneTexture>>> =
        const { RefCell::new(BTreeMap::new()) };
}

pub(super) fn live_texture(key: &str) -> Option<Arc<SceneTexture>> {
    LIVE_IMAGE_TEXTURES.with(|textures| textures.borrow().get(key).cloned())
}

pub(super) fn clear_live_textures() {
    LIVE_IMAGE_TEXTURES.with(|textures| textures.borrow_mut().clear());
}

fn publish_live_textures(entries: &BTreeMap<String, CachedImageTexture>) {
    let live = entries
        .iter()
        .filter_map(|(key, entry)| {
            entry
                .texture
                .as_ref()
                .map(|texture| (key.clone(), Arc::clone(texture)))
        })
        .collect();
    LIVE_IMAGE_TEXTURES.with(|textures| *textures.borrow_mut() = live);
}

fn image_limits() -> ImageLimits {
    ImageLimits {
        source_bytes: MAX_DECAL_TEXTURE_SOURCE_BYTES,
        dimension: MAX_DECAL_TEXTURE_DIMENSION,
        pixel_bytes: MAX_DECAL_TEXTURE_PIXEL_BYTES,
    }
}

/// The UI image decode entry point, shared by the texture refresh and tests:
/// it applies the same limits the cache charges against.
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
    stamp: StampState,
    bytes: u64,
    texture: Option<Arc<SceneTexture>>,
}

/// Owns uploaded UI image textures for one `UiLive` publication coordinator.
/// Entries are evicted when no longer referenced by the current UI snapshot,
/// reload when their source length/mtime stamp changes, and remain bounded by
/// the shared decal texture count and RGBA8 mip-chain byte budgets.
#[derive(Debug, Default)]
pub(super) struct UiImageTextures {
    manifest_checked: bool,
    direct: bool,
    manifest_id: Option<AssetId>,
    manifest_stamp: StampState,
    locations: Option<AssetLocations>,
    /// Test override; production uses `MAX_DECAL_TEXTURE_PIXEL_BYTES`.
    #[cfg_attr(not(test), allow(dead_code))]
    byte_budget: Option<u64>,
    entries: BTreeMap<String, CachedImageTexture>,
    #[cfg_attr(not(test), allow(dead_code))]
    fingerprint_calls: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    read_calls: u64,
    generation: u64,
}

pub(super) fn image_texture_keys(snapshot: &SceneUiSnapshot) -> BTreeSet<String> {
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

impl UiImageTextures {
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn texture_arc(&self, key: &str) -> Option<Arc<SceneTexture>> {
        self.entries
            .get(key)
            .and_then(|entry| entry.texture.clone())
    }

    fn refresh_manifest(&mut self, project: &AuthoringProject) {
        let direct = project.manifest.is_none();
        if direct {
            if self.manifest_checked && self.direct {
                return;
            }
            self.manifest_checked = true;
            self.direct = true;
            self.manifest_id = None;
            self.manifest_stamp = StampState::Missing;
            self.locations = None;
            return;
        }
        let manifest = project.manifest.as_ref().expect("manifest checked present");
        let stamp = source_stamp_state(&project.provider, manifest, 65_536);
        if self.manifest_checked
            && !self.direct
            && self.manifest_id.as_ref() == Some(manifest)
            && self.manifest_stamp == stamp
        {
            return;
        }
        self.manifest_checked = true;
        self.direct = false;
        self.manifest_id = Some(manifest.clone());
        self.manifest_stamp = stamp;
        self.locations = if matches!(stamp, StampState::Present(_)) {
            self.fingerprint_calls += 1;
            let verified = project.provider.fingerprint(manifest, 65_536).is_ok();
            if verified {
                self.read_calls += 1;
                project
                    .provider
                    .read(manifest, 65_536)
                    .ok()
                    .and_then(|bytes| std::str::from_utf8(&bytes).ok().map(str::to_owned))
                    .and_then(|text| AssetLocations::from_json(&text, 128, 65_536, 65_536).ok())
            } else {
                None
            }
        } else {
            None
        };
    }

    fn resolve_source(&self, key: &str) -> Option<SourcePath> {
        if self.direct {
            return SourcePath::new(key).ok();
        }
        self.locations
            .as_ref()
            .and_then(|locations| locations.source(&AssetId(key.to_owned())).cloned())
    }

    pub(super) fn refresh(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &AuthoringProject,
        snapshot: &SceneUiSnapshot,
    ) -> Result<(), EditorError> {
        let keys = image_texture_keys(snapshot);
        if keys.len() > MAX_DECAL_TEXTURES {
            return Err("UI image texture count budget exceeded".into());
        }
        if keys.is_empty() {
            if !self.entries.is_empty() {
                self.entries.clear();
                self.generation = self.generation.wrapping_add(1);
            }
            clear_live_textures();
            return Ok(());
        }
        self.refresh_manifest(project);
        let budget = self.byte_budget.unwrap_or(MAX_DECAL_TEXTURE_PIXEL_BYTES);
        let mut next = BTreeMap::new();
        let mut decoded_bytes = 0_u64;
        let mut changed = false;
        for key in keys {
            let Some(source) = self.resolve_source(&key) else {
                continue;
            };
            let source_id = source.observation_id();
            let stamp = source_stamp_state(
                &project.provider,
                &source_id,
                MAX_DECAL_TEXTURE_SOURCE_BYTES,
            );
            if let Some(previous) = self.entries.get(&key)
                && previous.source == source.as_str()
                && previous.stamp == stamp
            {
                decoded_bytes = decoded_bytes.saturating_add(previous.bytes);
                if decoded_bytes > budget {
                    return Err("UI image texture byte budget exceeded".into());
                }
                next.insert(key, previous.clone());
                continue;
            }
            changed = true;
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
                    .map_err(|error| EditorError::from(error.to_string()))?;
                texture = Some(Arc::new(uploaded));
            }
            next.insert(
                key,
                CachedImageTexture {
                    source: source.as_str().to_owned(),
                    stamp,
                    bytes,
                    texture,
                },
            );
        }
        if self.entries.len() != next.len()
            || !next.keys().all(|key| self.entries.contains_key(key))
        {
            changed = true;
        }
        self.entries = next;
        if changed {
            self.generation = self.generation.wrapping_add(1);
            publish_live_textures(&self.entries);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::UiElement;
    use voxy_scene::{SceneGraph, Transform};

    #[test]
    fn image_texture_keys_are_collected_from_valid_snapshot_images() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        let mut snapshot = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 2).unwrap();
        assert!(image_texture_keys(&snapshot).is_empty());
        {
            let image = snapshot.elements[0].image.insert(Default::default());
            image.texture = "textures/panel.png".into();
        }
        assert_eq!(
            image_texture_keys(&snapshot)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["textures/panel.png".to_owned()]
        );
        // Invalid descriptors never request textures.
        snapshot.elements[0].image.as_mut().unwrap().texture.clear();
        assert!(image_texture_keys(&snapshot).is_empty());
    }

    #[test]
    fn direct_projects_resolve_logical_keys_as_relative_paths() {
        let project =
            AuthoringProject::new(&std::env::temp_dir(), &crate::InputRecipe::Direct).unwrap();
        let mut cache = UiImageTextures::default();
        cache.refresh_manifest(&project);
        let source = cache.resolve_source("textures/panel.png").unwrap();
        assert_eq!(source.as_str(), "textures/panel.png");
        assert!(cache.texture_arc("textures/panel.png").is_none());
        assert!(cache.resolve_source("").is_none());
    }

    #[test]
    fn video_sheet_runtime_texture_reaches_the_editor_preload_keys() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let video: voxy_gameplay::VideoPlayerElement = serde_json::from_value(serde_json::json!({
            "frames_per_second": 10.0,
            "autoplay": true,
            "sheet": {"texture": "textures/atlas.png", "columns": 2, "rows": 2, "frame_count": 4}
        }))
        .unwrap();
        scene.insert_component(owner, video).unwrap();
        let mut video = voxy_gameplay::SceneVideoRuntime::build(&mut scene, 4).unwrap();
        video.step(&mut scene, 0.1).unwrap();
        let mut ui = voxy_gameplay::SceneUiRuntime::new(4);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let snapshot = ui.snapshot().unwrap();
        let image = snapshot.elements[0].image.as_ref().unwrap();
        assert_eq!(image.texture, "textures/atlas.png");
        assert_eq!((image.uv_min, image.uv_max), ([0.5, 0.0], [1.0, 0.5]));
        assert_eq!(
            image_texture_keys(snapshot).into_iter().collect::<Vec<_>>(),
            vec!["textures/atlas.png".to_owned()]
        );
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
    fn decoded_gif_atlas_drives_the_video_sheet_uv_path() {
        let bytes = gif_clip();
        let atlas = decode_ui_image(&bytes).expect("GIF UI image decodes through the editor");
        let info = atlas.gif().expect("GIF atlas metadata").clone();
        assert_eq!((atlas.width(), atlas.height()), (4, 4));
        assert_eq!((info.frame_count, info.columns, info.rows), (3, 2, 2));
        assert_eq!((info.frame_width, info.frame_height), (2, 2));
        assert_eq!(info.delays_cs, vec![5, 5, 5]);
        assert_eq!(info.average_frames_per_second(), Some(20.0));

        // The author copies the auto-grid metadata into the sheet descriptor
        // and sets source_size to one GIF frame's pixel dimensions.
        let player: voxy_gameplay::VideoPlayerElement = serde_json::from_value(serde_json::json!({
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
        .expect("GIF sheet descriptor");
        assert!(player.valid());
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [0.5; 2],
                    color: [1.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: None,
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::UiImage {
                    texture: "ui/authored".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, player).unwrap();
        let mut video = voxy_gameplay::SceneVideoRuntime::build(&mut scene, 4).unwrap();
        // 20 fps: 0.05 s advances exactly one frame, from the initial 0 to 1.
        video.step(&mut scene, 0.05).unwrap();
        let mut ui = voxy_gameplay::SceneUiRuntime::new(4);
        ui.refresh(&scene, [100.0; 2]).unwrap();
        let snapshot = ui.snapshot().unwrap();
        let image = snapshot.elements[0].image.as_ref().unwrap();
        assert_eq!(image.texture, "ui/clip.gif");
        assert_eq!((image.uv_min, image.uv_max), ([0.5, 0.0], [1.0, 0.5]));
        assert_eq!(image.source_size, Some([2.0, 2.0]));
        // Sampling the atlas at the centre of the UV-selected cell picks
        // frame 1, which is solid green.
        let center_u = (image.uv_min[0] + image.uv_max[0]) * 0.5;
        let center_v = (image.uv_min[1] + image.uv_max[1]) * 0.5;
        let x = ((center_u * atlas.width() as f32) as u32).min(atlas.width() - 1);
        let y = ((center_v * atlas.height() as f32) as u32).min(atlas.height() - 1);
        let offset = ((y * atlas.width() + x) * 4) as usize;
        assert_eq!(&atlas.rgba()[offset..offset + 4], &[0, 255, 0, 255]);
        assert_eq!(
            image_texture_keys(snapshot).into_iter().collect::<Vec<_>>(),
            vec!["ui/clip.gif".to_owned()]
        );
    }
}
