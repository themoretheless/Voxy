//! UI raster images of the editor and the copy its frame overlay binds.
use crate::EditorError;
use crate::app::textures::ProjectTextures;
use crate::prefab_authoring::AuthoringProject;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use voxy_gameplay::SceneUiSnapshot;
use voxy_presentation::CachedTexture;
use voxy_render::{SceneRenderer, SceneTexture};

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

fn publish_live_textures(entries: &BTreeMap<String, CachedTexture>) {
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

/// UI images of one `UiLive` publication coordinator.
#[derive(Debug)]
pub(super) struct UiImageTextures {
    textures: ProjectTextures,
    generation: u64,
}

impl Default for UiImageTextures {
    fn default() -> Self {
        Self {
            textures: ProjectTextures::new("UI image"),
            generation: 0,
        }
    }
}

impl UiImageTextures {
    /// Grows whenever an image appears, changes or goes away.
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn texture_arc(&self, key: &str) -> Option<Arc<SceneTexture>> {
        self.textures
            .cache
            .entries()
            .get(key)
            .and_then(|entry| entry.texture.clone())
    }

    pub(super) fn refresh(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &AuthoringProject,
        snapshot: &SceneUiSnapshot,
    ) -> Result<(), EditorError> {
        let keys = voxy_presentation::ui_image_texture_keys(snapshot);
        if self
            .textures
            .refresh(renderer, device, queue, project, &keys)?
        {
            self.generation = self.generation.wrapping_add(1);
            publish_live_textures(self.textures.cache.entries());
        }
        if keys.is_empty() {
            clear_live_textures();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a physical GPU adapter"]
    fn an_image_replaced_on_disk_reaches_the_frame_overlay() {
        let root = std::env::temp_dir().join(format!(
            "voxy-editor-ui-images-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let burn = include_bytes!(
            "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
        );
        let soot = include_bytes!(
            "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
        );
        std::fs::write(root.join("panel.png"), burn).unwrap();
        let project = AuthoringProject::new(&root, &crate::InputRecipe::Direct).unwrap();
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);

        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let element: voxy_gameplay::UiElement = serde_json::from_str(
            r#"{"origin":[0,0],"size":[1,1],"color":[1,1,1,1],"layer":0,"enabled":true,
                "action":null,"text":null}"#,
        )
        .unwrap();
        let image: voxy_gameplay::UiImage = serde_json::from_str(
            r#"{"texture":"panel.png","uv_min":[0,0],"uv_max":[1,1],"borders":[0,0,0,0],
                "tint":[1,1,1,1]}"#,
        )
        .unwrap();
        scene.insert_component(owner, element).unwrap();
        let empty = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 8).unwrap();
        scene.insert_component(owner, image).unwrap();
        let shown = voxy_gameplay::extract_scene_ui(&scene, [100.0; 2], 8).unwrap();

        let mut images = UiImageTextures::default();
        let mut refresh = |snapshot: &SceneUiSnapshot| {
            images
                .refresh(&renderer, &device, &queue, &project, snapshot)
                .unwrap();
            (images.generation(), images.texture_arc("panel.png"))
        };
        let (generation, first) = refresh(&shown);
        let first = first.unwrap();
        assert_eq!(generation, 1);
        assert!(Arc::ptr_eq(&first, &live_texture("panel.png").unwrap()));
        assert_eq!(refresh(&shown).0, 1);

        std::fs::write(root.join("panel.png"), soot).unwrap();
        let (generation, second) = refresh(&shown);
        let second = second.unwrap();
        assert_eq!(generation, 2);
        assert!(!Arc::ptr_eq(&first, &second));
        assert!(Arc::ptr_eq(&second, &live_texture("panel.png").unwrap()));

        let (generation, gone) = refresh(&empty);
        assert_eq!(generation, 3);
        assert!(gone.is_none() && live_texture("panel.png").is_none());
        assert_eq!(refresh(&empty).0, 3);
        std::fs::remove_dir_all(root).ok();
    }
}
