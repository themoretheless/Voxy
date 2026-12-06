//! Import-setting drafts share the scene undo store; files change only on Save.
use super::{App, InspectorMode};
use std::collections::BTreeMap;
use voxy_gameplay::AudioImportConfig;
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct AudioSettingsDraft {
    pub(super) config: AudioImportConfig,
    pub(super) source: String,
    pub(super) observations: Vec<(String, [u8; 32])>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct ModelSettingsDraft {
    pub(super) config: super::import::ModelImportConfig,
    pub(super) source: String,
    pub(super) sidecar_existed: bool,
    pub(super) observations: Vec<(String, [u8; 32])>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
pub(super) enum ImportSettingsDraft {
    Audio(AudioSettingsDraft),
    Model(ModelSettingsDraft),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ActiveImportConfig {
    Audio(AudioImportConfig),
    Model(super::import::ModelImportConfig),
}

type Drafts = BTreeMap<String, ImportSettingsDraft>;

/// Geometry settings are applied by both the editor and the standalone player
/// only to static models without certified LOD. Animated/skinned/LOD models have
/// no shared transform path, so the editor refuses those settings instead of
/// saving a no-op.
fn model_settings_apply_to(asset: &crate::import::EditorAsset) -> bool {
    asset.animated.is_none() && asset.lod.is_none() && asset.skinned_lod.is_none()
}

fn unsupported_model_settings() -> Box<dyn std::error::Error> {
    "model import settings are not supported for animated, skinned or certified-LOD models".into()
}
impl App {
    fn selected_import_target(&self) -> Result<(String, bool), Box<dyn std::error::Error>> {
        let node = *self
            .instances
            .get(self.selected)
            .ok_or("no selected object")?;
        if let Some(id) = self
            .scene
            .component::<voxy_gameplay::AudioSource>(node)?
            .and_then(|source| source.import_settings.clone())
        {
            return Ok((id, true));
        }
        if let Some(model) = self.scene.component::<super::ModelInstance>(node)? {
            return Ok((format!("model:{}", model.asset.0), false));
        }
        Err("select an audio source with import_settings or a 3D model object".into())
    }
    fn settings_drafts(&self) -> Result<Drafts, Box<dyn std::error::Error>> {
        let value = self
            .authoring
            .history
            .as_ref()
            .ok_or("missing history")?
            .auxiliary();
        if value.is_null() {
            Ok(Drafts::new())
        } else {
            Ok(serde_json::from_value(value.clone())?)
        }
    }
    pub(crate) fn active_import_config(&self) -> Option<ActiveImportConfig> {
        let (key, _) = self.selected_import_target().ok()?;
        match self.settings_drafts().ok()?.get(&key)? {
            ImportSettingsDraft::Audio(d) => Some(ActiveImportConfig::Audio(d.config)),
            ImportSettingsDraft::Model(d) => Some(ActiveImportConfig::Model(d.config)),
        }
    }
    #[cfg(test)]
    pub(super) fn settings_config(&self) -> Option<AudioImportConfig> {
        match self.active_import_config()? {
            ActiveImportConfig::Audio(cfg) => Some(cfg),
            ActiveImportConfig::Model(_) => None,
        }
    }
    pub(super) fn open_audio_settings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let (key, is_audio) = self.selected_import_target()?;
        let (draft, source) = if is_audio {
            let d = self
                .authoring
                .authoring_project
                .audio_settings_draft(&key)?;
            let src = d.source.clone();
            (ImportSettingsDraft::Audio(d), src)
        } else {
            let asset = key.strip_prefix("model:").unwrap_or(&key);
            let supported = self
                .catalog
                .snapshot(&voxy_assets::AssetId(asset.to_owned()))
                .ok_or("wait for the model to load before editing import settings")
                .map(|snapshot| model_settings_apply_to(snapshot.value()))?;
            if !supported {
                return Err(unsupported_model_settings());
            }
            let d = self
                .authoring
                .authoring_project
                .model_settings_draft(asset)?;
            let src = d.source.clone();
            (ImportSettingsDraft::Model(d), src)
        };
        let mut drafts = self.settings_drafts()?;
        if drafts.len() >= 128 && !drafts.contains_key(&key) {
            return Err("settings draft capacity exceeded".into());
        }
        drafts.insert(key, draft);
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit_auxiliary(
                serde_json::to_value(drafts)?,
                &self.authoring.authoring_project.registry,
            )?;
        self.authoring.settings_written.remove(&source);
        self.inspector = InspectorMode::ImportSettings;
        Ok(())
    }
    pub(super) fn edit_audio_settings(
        &mut self,
        index: usize,
        value: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (key, _) = self.selected_import_target()?;
        let mut drafts = self.settings_drafts()?;
        let draft = drafts
            .get_mut(&key)
            .ok_or("reopen import settings after undo/load")?;
        match draft {
            ImportSettingsDraft::Audio(audio) => {
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "import limits require whole nonnegative numbers")?;
                match index {
                    0 => audio.config.max_input_bytes = parsed,
                    1 => audio.config.max_frames = parsed,
                    2 => audio.config.max_filter_evaluations = parsed,
                    _ => return Err("unknown import setting".into()),
                }
                audio.config.settings(48000)?;
            }
            ImportSettingsDraft::Model(model) => {
                let parse_bool = |s: &str| -> Result<bool, Box<dyn std::error::Error>> {
                    match s.trim() {
                        "0" | "false" => Ok(false),
                        "1" | "true" => Ok(true),
                        _ => Err("toggle setting expects 0 or 1".into()),
                    }
                };
                match index {
                    0 => model.config.uniform_scale = value.parse::<f32>()?,
                    1 => model.config.swap_yz = parse_bool(value)?,
                    2 => model.config.flip_v = parse_bool(value)?,
                    3 => model.config.texture_linear = parse_bool(value)?,
                    4 => model.config.texture_mips = parse_bool(value)?,
                    _ => return Err("unknown model import setting".into()),
                }
                model.config.validate()?;
            }
        }
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit_auxiliary(
                serde_json::to_value(drafts)?,
                &self.authoring.authoring_project.registry,
            )?;
        self.field = None;
        Ok(())
    }
    pub(super) fn save_audio_settings(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let (key, _) = self.selected_import_target()?;
        let drafts = self.settings_drafts()?;
        let draft = drafts
            .get(&key)
            .ok_or("open import settings before saving")?;
        let (source, digest) = match draft {
            ImportSettingsDraft::Audio(audio) => {
                let d = self
                    .authoring
                    .authoring_project
                    .save_audio_settings(audio, &self.authoring.settings_written)?;
                (audio.source.clone(), d)
            }
            ImportSettingsDraft::Model(model) => {
                if let Some(asset) = key.strip_prefix("model:") {
                    let supported = self
                        .catalog
                        .snapshot(&voxy_assets::AssetId(asset.to_owned()))
                        .is_some_and(|snapshot| model_settings_apply_to(snapshot.value()));
                    if !supported {
                        return Err(unsupported_model_settings());
                    }
                }
                let d = self
                    .authoring
                    .authoring_project
                    .save_model_settings(model, &self.authoring.settings_written)?;
                if let Some(asset) = key.strip_prefix("model:") {
                    self.reload.insert(voxy_assets::AssetId(asset.to_owned()));
                }
                (model.source.clone(), d)
            }
        };
        self.authoring.settings_written.insert(source, digest);
        if let Some(window) = &self.window {
            window.set_title("Voxy — import settings saved");
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use winit::keyboard::KeyCode;
    #[test]
    fn manifest_relocation_rejects_stale_settings_save_until_explicit_reload() {
        let root = std::env::temp_dir().join(format!(
            "voxy-settings-binding-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let a = root.join("a.json");
        let b = root.join("b.json");
        let config = AudioImportConfig {
            version: 1,
            max_input_bytes: 1024,
            max_frames: 10,
            max_filter_evaluations: 650,
        };
        config.save_file(&a).unwrap();
        config.save_file(&b).unwrap();
        let manifest = root.join("assets.json");
        let write_manifest = |source| {
            std::fs::write(
                &manifest,
                serde_json::to_vec(&serde_json::json!({
                    "version": 1, "assets": [{"asset": "settings", "source": source}]
                }))
                .unwrap(),
            )
            .unwrap();
        };
        write_manifest("a.json");
        let project = super::super::prefab_authoring::AuthoringProject::new(
            &root,
            &super::super::InputRecipe::Manifest(voxy_assets::AssetId("assets.json".into())),
        )
        .unwrap();
        let mut stale = project.audio_settings_draft("settings").unwrap();
        stale.config.max_frames = 9;
        write_manifest("b.json");
        assert!(
            project
                .save_audio_settings(&stale, &BTreeMap::new())
                .is_err()
        );
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(&a).unwrap()).unwrap(),
            config
        );
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(&b).unwrap()).unwrap(),
            config
        );
        let mut refreshed = project.audio_settings_draft("settings").unwrap();
        refreshed.config.max_frames = 9;
        project
            .save_audio_settings(&refreshed, &BTreeMap::new())
            .unwrap();
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(&b).unwrap())
                .unwrap()
                .max_frames,
            9
        );
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(&a).unwrap()).unwrap(),
            config
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    pub(crate) fn verify_settings_editor(app: &mut App, path: &std::path::Path) {
        let scene = app.authoring_document().unwrap();
        let original = std::fs::read(path).unwrap();
        let composition = app.authoring.history.as_ref().unwrap().metadata().clone();
        app.panel_action(super::super::panels::Action::AudioSettingsLoad)
            .unwrap();
        assert_eq!(app.inspector, InspectorMode::ImportSettings);
        app.panel_action(super::super::panels::Action::Field(1))
            .unwrap();
        app.field_key(KeyCode::Digit1, Some("9")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        assert_eq!(app.settings_config().unwrap().max_frames, 9);
        app.panel_action(super::super::panels::Action::Field(2))
            .unwrap();
        app.field_key(KeyCode::Digit1, Some("27000001")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        assert_eq!(
            app.settings_config().unwrap().max_filter_evaluations,
            27_000_001
        );
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.settings_config().unwrap().max_filter_evaluations, 650);
        assert_eq!(std::fs::read(path).unwrap(), original);
        app.edit_key(KeyCode::F5).unwrap();
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(path).unwrap())
                .unwrap()
                .max_frames,
            9
        );
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.settings_config().unwrap().max_frames, 10);
        app.panel_action(super::super::panels::Action::AudioSettingsSave)
            .unwrap();
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(path).unwrap())
                .unwrap()
                .max_frames,
            10
        );
        app.edit_key(KeyCode::KeyY).unwrap();
        assert_eq!(app.settings_config().unwrap().max_frames, 9);
        let outside = AudioImportConfig {
            max_frames: 8,
            ..app.settings_config().unwrap()
        };
        outside.save_file(path).unwrap();
        assert!(
            app.panel_action(super::super::panels::Action::AudioSettingsSave)
                .is_err()
        );
        assert_eq!(
            AudioImportConfig::from_json(&std::fs::read(path).unwrap()).unwrap(),
            outside
        );
        app.edit_key(KeyCode::F9).unwrap();
        assert_eq!(app.settings_config().unwrap().max_frames, 8);
        app.panel_action(super::super::panels::Action::Field(1))
            .unwrap();
        app.field_key(KeyCode::Digit1, Some("0")).unwrap();
        assert!(app.field_key(KeyCode::Enter, None).is_err());
        assert_eq!(app.settings_config().unwrap().max_frames, 8);
        app.panel_action(super::super::panels::Action::Field(1))
            .unwrap();
        app.field_key(KeyCode::Digit1, Some("10")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        app.panel_action(super::super::panels::Action::AudioSettingsSave)
            .unwrap();
        assert_eq!(app.authoring_document().unwrap(), scene);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &composition
        );
        println!(
            "EDITOR IMPORT SETTINGS PASS: staged edits, undo/redo after save, external conflict and validated reload"
        );
    }

    fn assert_light_only_object_rejects_color_swatch(app: &mut App) {
        app.edit_key(KeyCode::KeyD).unwrap();
        let light_node = *app.instances.last().unwrap();
        app.scene
            .remove_component::<crate::SceneMaterial>(light_node)
            .unwrap();
        app.scene
            .insert_component(light_node, crate::DirectionalLight::default())
            .unwrap();
        app.commit_authoring().unwrap();
        app.selected = app.instances.len() - 1;
        let before = app.authoring_document().unwrap();
        assert!(
            app.panel_action(crate::panels::Action::ColorPreset(2))
                .is_err()
        );
        assert!(
            app.scene
                .component::<crate::SceneMaterial>(light_node)
                .unwrap()
                .is_none()
        );
        assert_eq!(app.authoring_document().unwrap(), before);
    }

    #[test]
    fn model_sidecar_import_settings_and_color_swatch_presets_work_end_to_end() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj_dir = temp.0.join("model_settings_proj");
        let proj = crate::project::create(&proj_dir, "ModelSettings").unwrap();
        std::fs::write(
            proj_dir.join("prop.obj"),
            "v 0 0 0\nv 1 0 0\nv 0 2 0\nvt 0 0\nvt 1 0\nvt 0 1\nf 1/1 2/2 3/3\n",
        )
        .unwrap();
        std::fs::write(
            proj_dir.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"prop","source":"prop.obj"}]}"#,
        )
        .unwrap();
        std::fs::write(
            proj_dir.join("main.scene.json"),
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "objects": [{
                    "id": "prop-node",
                    "parent": null,
                    "name": "Prop Node",
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": { "editor.model.v1": "prop" }
                }]
            }))
            .unwrap(),
        )
        .unwrap();

        let mut app = App::from_project(&proj).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while app
            .catalog
            .snapshot(&voxy_assets::AssetId("prop".into()))
            .is_none()
        {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        // 1. Open model import settings via panel action, scale by 3.0, flip V, save sidecar.
        app.panel_action(crate::panels::Action::AudioSettingsLoad)
            .unwrap();
        assert_eq!(app.inspector, InspectorMode::ImportSettings);
        app.panel_action(crate::panels::Action::Field(0)).unwrap();
        app.field_key(KeyCode::Digit3, Some("3.0")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        app.panel_action(crate::panels::Action::Field(2)).unwrap();
        app.field_key(KeyCode::Digit1, Some("1")).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
        app.panel_action(crate::panels::Action::AudioSettingsSave)
            .unwrap();

        let sidecar_path = proj_dir.join("prop.obj.import.json");
        assert!(sidecar_path.is_file());
        let saved_cfg =
            crate::import::ModelImportConfig::from_json(&std::fs::read(&sidecar_path).unwrap())
                .unwrap();
        assert!((saved_cfg.uniform_scale - 3.0).abs() < 1e-6);
        assert!(saved_cfg.flip_v);

        // Wait for queued hot-reload of `prop` and verify vertices scaled by 3.0!
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            app.tick().unwrap();
            let snap = app
                .catalog
                .snapshot(&voxy_assets::AssetId("prop".into()))
                .unwrap();
            if (snap.value().mesh.vertices()[1].position[0] - 3.0).abs() < 1e-5 {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        // 2. Switch to Material inspector and click interactive color swatch preset #1.
        app.edit_key(KeyCode::KeyM).unwrap();
        assert_eq!(app.inspector, InspectorMode::Material);
        app.panel_action(crate::panels::Action::ColorPreset(1))
            .unwrap();
        let mat = app
            .scene
            .component::<crate::SceneMaterial>(app.instances[0])
            .unwrap()
            .unwrap();
        assert!((mat.tint[0] - 0.95).abs() < 1e-5);

        // 3. A light-only object has no color: the swatch must not add a stray material.
        assert_light_only_object_rejects_color_swatch(&mut app);
        app.stop_workers().unwrap();
    }

    #[test]
    fn skinned_model_import_settings_are_rejected_instead_of_saved_as_noops() {
        let temp = crate::project_prefab_tests::Temp::new();
        let proj_dir = temp.0.join("skinned_settings_proj");
        let proj = crate::project::create(&proj_dir, "SkinnedSettings").unwrap();
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/animated-triangle.glb");
        std::fs::copy(&fixture, proj_dir.join("hero.glb")).unwrap();
        std::fs::write(
            proj_dir.join("assets.json"),
            r#"{"version":1,"assets":[{"asset":"hero","source":"hero.glb"}]}"#,
        )
        .unwrap();
        std::fs::write(
            proj_dir.join("main.scene.json"),
            serde_json::to_string_pretty(&serde_json::json!({
                "version": 1,
                "objects": [{
                    "id": "hero-node",
                    "parent": null,
                    "name": "Hero",
                    "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0],
                    "scale": [1.0, 1.0, 1.0],
                    "components": { "editor.model.v1": "hero" }
                }]
            }))
            .unwrap(),
        )
        .unwrap();

        let mut app = App::from_project(&proj).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while app
            .catalog
            .snapshot(&voxy_assets::AssetId("hero".into()))
            .is_none()
        {
            app.tick().unwrap();
            assert!(std::time::Instant::now() < deadline, "model did not import");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let error = app
            .panel_action(crate::panels::Action::AudioSettingsLoad)
            .expect_err("skinned model settings must be rejected");
        assert!(error.to_string().contains("skinned"), "{error}");
        assert_ne!(app.inspector, InspectorMode::ImportSettings);
        app.stop_workers().unwrap();
    }
}
