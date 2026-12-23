//! Images of the open project that decals, particles and the UI refer to.
use crate::EditorError;
use crate::prefab_authoring::AuthoringProject;
use std::collections::BTreeSet;
use voxy_assets::{AssetId, AssetLocations, SourcePath};
use voxy_presentation::{SourceState, TextureCache};
use voxy_render::{SceneGeometry, SceneRenderer};

const MANIFEST_BYTES: usize = 65_536;

/// One uploaded particle overlay draw: its geometry plus the logical texture
/// key the viewport looks up when it assembles the draws in painter order.
#[derive(Debug)]
pub(crate) struct UploadedParticleBatch {
    pub(crate) texture: Option<String>,
    pub(crate) geometry: SceneGeometry,
}

/// Finds the file of a logical key: through the asset manifest, or as a path
/// inside the project when the project has no manifest.
#[derive(Debug, Default)]
struct ProjectSources {
    direct: bool,
    manifest: Option<(AssetId, SourceState)>,
    locations: Option<AssetLocations>,
    #[cfg_attr(not(test), allow(dead_code))]
    reads: u64,
}

impl ProjectSources {
    /// Reads the manifest again when it changed.
    fn refresh(&mut self, project: &AuthoringProject) {
        self.direct = project.manifest.is_none();
        let Some(manifest) = &project.manifest else {
            self.manifest = None;
            self.locations = None;
            return;
        };
        let state = SourceState::observe(&project.provider, manifest, MANIFEST_BYTES);
        if self
            .manifest
            .as_ref()
            .is_some_and(|(id, seen)| id == manifest && *seen == state)
        {
            return;
        }
        self.manifest = Some((manifest.clone(), state));
        self.locations = None;
        if matches!(state, SourceState::Present(_)) {
            self.reads += 1;
            self.locations = project
                .provider
                .read(manifest, MANIFEST_BYTES)
                .ok()
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .and_then(|text| {
                    AssetLocations::from_json(&text, 128, MANIFEST_BYTES, MANIFEST_BYTES).ok()
                });
        }
    }

    fn find(&self, key: &str) -> Option<SourcePath> {
        if self.direct {
            return SourcePath::new(key).ok();
        }
        self.locations
            .as_ref()?
            .source(&AssetId(key.to_owned()))
            .cloned()
    }
}

/// Images of one kind, kept in step with the project files.
#[derive(Debug)]
pub(crate) struct ProjectTextures {
    sources: ProjectSources,
    pub(crate) cache: TextureCache,
}

impl ProjectTextures {
    /// `kind` names the images in error messages.
    pub(crate) fn new(kind: &'static str) -> Self {
        Self {
            sources: ProjectSources::default(),
            cache: TextureCache::new(kind),
        }
    }

    /// Loads the images `keys` name and reports whether anything changed.
    pub(crate) fn refresh(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &AuthoringProject,
        keys: &BTreeSet<String>,
    ) -> Result<bool, EditorError> {
        let sources = &mut self.sources;
        // The manifest is looked at once per refresh, and only when needed.
        let mut current = false;
        let source = |key: &str| {
            if !std::mem::replace(&mut current, true) {
                sources.refresh(project);
            }
            sources.find(key)
        };
        Ok(self
            .cache
            .refresh(renderer, device, queue, &project.provider, keys, source)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_project_paths_without_a_manifest() {
        let project =
            AuthoringProject::new(&std::env::temp_dir(), &crate::InputRecipe::Direct).unwrap();
        let mut sources = ProjectSources::default();
        assert!(sources.find("textures/panel.png").is_none());
        sources.refresh(&project);
        assert_eq!(
            sources.find("textures/panel.png").unwrap().as_str(),
            "textures/panel.png"
        );
        assert!(sources.find("").is_none());
    }

    #[test]
    fn keys_go_through_the_manifest_when_there_is_one() {
        let root = std::env::temp_dir().join(format!(
            "voxy-editor-sources-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"burn","source":"textures/burn.png"}]}"#,
        )
        .unwrap();
        let project = AuthoringProject::new(
            &root,
            &crate::InputRecipe::Manifest(AssetId("assets.json".into())),
        )
        .unwrap();
        let mut sources = ProjectSources::default();
        sources.refresh(&project);
        sources.refresh(&project);
        assert_eq!(sources.reads, 1);
        assert_eq!(sources.find("burn").unwrap().as_str(), "textures/burn.png");
        assert!(sources.find("textures/burn.png").is_none());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    #[ignore = "requires a physical GPU adapter"]
    fn textures_follow_the_asset_manifest() {
        let root = std::env::temp_dir().join(format!(
            "voxy-editor-textures-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("textures")).unwrap();
        for (name, bytes) in [
            (
                "burn",
                include_bytes!(
                    "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
                )
                .as_slice(),
            ),
            (
                "soot",
                include_bytes!(
                    "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
                )
                .as_slice(),
            ),
        ] {
            std::fs::write(root.join(format!("textures/{name}.png")), bytes).unwrap();
        }
        let manifest = root.join("assets.json");
        let burn = r#"{"asset":"burn","source":"textures/burn.png"}"#;
        let list = |assets: &str| format!(r#"{{"version":1,"assets":[{assets}]}}"#);
        std::fs::write(&manifest, list(burn)).unwrap();
        let project = AuthoringProject::new(
            &root,
            &crate::InputRecipe::Manifest(AssetId("assets.json".into())),
        )
        .unwrap();
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mut textures = ProjectTextures::new("decal");
        let mut refresh = |names: &[&str]| {
            let keys = names.iter().map(|name| (*name).to_owned()).collect();
            let result = textures.refresh(&renderer, &device, &queue, &project, &keys);
            let loaded: Vec<_> = textures
                .cache
                .entries()
                .iter()
                .filter(|(_, entry)| entry.texture.is_some())
                .map(|(key, entry)| format!("{key}={}", entry.source.as_str()))
                .collect();
            let reads = textures.sources.reads + textures.cache.reads();
            (result.map_err(|error| error.to_string()), loaded, reads)
        };

        // Nothing to load, or too much of it: the manifest is not even read.
        assert_eq!(refresh(&[]), (Ok(false), vec![], 0));
        let names: Vec<_> = (0..=voxy_gameplay::MAX_DECAL_TEXTURES)
            .map(|index| format!("texture-{index}"))
            .collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let (result, _, reads) = refresh(&names);
        assert_eq!(result.unwrap_err(), "decal texture count budget exceeded");
        assert_eq!(reads, 0);

        // A key the manifest does not list is no image. Both files are read once.
        let only_burn = vec!["burn=textures/burn.png".to_owned()];
        let both = ["burn", "soot"];
        assert_eq!(refresh(&both), (Ok(true), only_burn.clone(), 2));
        assert_eq!(refresh(&both), (Ok(false), only_burn, 2));

        // A changed manifest is read once more and its new image appears.
        let soot = r#"{"asset":"soot","source":"textures/soot.png"}"#;
        std::fs::write(&manifest, list(&format!("{burn},{soot}"))).unwrap();
        let loaded = vec![
            "burn=textures/burn.png".to_owned(),
            "soot=textures/soot.png".to_owned(),
        ];
        assert_eq!(refresh(&both), (Ok(true), loaded.clone(), 4));
        assert_eq!(refresh(&both), (Ok(false), loaded, 4));

        // A key may move to another file, and a broken manifest lists nothing.
        let moved = r#"{"asset":"burn","source":"textures/soot.png"}"#;
        std::fs::write(&manifest, list(moved)).unwrap();
        let (result, loaded, reads) = refresh(&both);
        assert_eq!((result, reads), (Ok(true), 6));
        assert_eq!(loaded, ["burn=textures/soot.png"]);
        std::fs::write(&manifest, "{").unwrap();
        assert_eq!(refresh(&both), (Ok(true), vec![], 7));
        std::fs::remove_dir_all(root).ok();
    }
}
