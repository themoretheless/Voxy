//! Project model insertion shares the authoring relink worker and regular
//! resource watcher. Only the editor owner can commit a scene history step.
use crate::prefab_authoring::model_insertion::ModelInput;
use crate::*;

/// Run the vertex pass on the import worker. Derive an aspect-independent
/// game camera for a new project with room for the authoring panels. The
/// view belongs to the scene so packaging and reopening keep the same shot.
pub(super) fn initial_view(asset: &import::EditorAsset) -> Option<EditorCamera> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for vertex in asset.mesh.vertices() {
        let p = Vec3::from_array(vertex.position);
        min = min.min(p);
        max = max.max(p);
    }
    let mut view = EditorCamera::default();
    view.yaw = 0.62;
    view.pitch = 0.42;
    view.fit_bounds(min.as_dvec3(), max.as_dvec3(), glam::Vec2::ONE)
        .ok()?;
    view.distance = (view.distance * 1.55).min(10_000.);
    Some(view)
}

impl App {
    pub(crate) fn inserting_model(&self) -> bool {
        self.model_relink
            .as_ref()
            .is_some_and(|job| job.insert.is_some())
    }

    pub(super) fn check_model_edit(&self) -> Result<(), EditorError> {
        if self.standalone
            || self.model_package.is_some()
            || self.build.project.is_none()
            || !matches!(self.import_recipe, InputRecipe::Manifest(_))
        {
            return Err("open an editable project to import models".into());
        }
        if self.play.playing.is_some()
            || self.audio.is_pending()
            || self.resource_checkpoint.is_some()
            || self.restore_barrier.is_some()
            || self.drag.is_some()
            || self.retarget_draft.is_some()
            || self.field.is_some()
            || self.build.worker.is_some()
        {
            return Err("finish the current operation before importing a model".into());
        }
        if self.authoring.autosave.pending_recovery.is_some()
            || self.authoring.autosave.recovery_error.is_some()
        {
            return Err("recover or discard the autosave before importing".into());
        }
        Ok(())
    }
    pub(super) fn check_model_insertion(&self) -> Result<(), EditorError> {
        self.check_model_edit()?;
        if self.instances.len() >= scene_limits::OBJECTS
            || self.authoring.next_object_id == u64::MAX
        {
            return Err("scene object capacity reached".into());
        }
        Ok(())
    }

    pub(crate) fn add_model(&mut self, input: ModelInput) -> Result<(), EditorError> {
        self.check_model_insertion()?;
        // The final identity is assigned from the verified manifest and the
        // project-relative file on the worker, including existing bindings.
        self.schedule_model(AssetId(String::new()), input)?;
        self.panel_cache = None;
        Ok(())
    }

    #[cfg(feature = "project-browser")]
    pub(super) fn choose_model(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.check_model_insertion()?;
        if self.inserting_model() {
            return Err("finish importing the current model first".into());
        }
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Add model to scene")
            .set_directory(self.authoring.authoring_project.root())
            .add_filter("3D models", &["glb", "obj", "gltf", "vmodel", "r"])
            .pick_file()
        {
            self.add_model(ModelInput::File(path))?;
        }
        Ok(())
    }

    pub(super) fn place_imported_model(
        &mut self,
        asset: &AssetId,
        label: &str,
        initial: Option<&EditorCamera>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.check_model_insertion()?;
        let mut document = self.authoring_document()?;
        let id = ObjectId(format!("model-{}", self.authoring.next_object_id));
        let empty = document.objects.is_empty();
        let translation = if empty {
            [0.; 3]
        } else if self.camera.legacy {
            [0., 0., 0.5]
        } else {
            // Start beside existing geometry, in view. Keep the asset's
            // local origin and native units intact in the exported scene.
            let (sin, cos) = self.camera.yaw.sin_cos();
            let right = Vec3::new(cos, 0., -sin);
            let index = self.scene.components::<ModelInstance>().count();
            let side = if index.is_multiple_of(2) { -1. } else { 1. };
            let offset = (index.div_ceil(2) as f32 * 0.31).min(0.42);
            let pivot = initial.map_or(Vec3::ZERO, |view| view.target);
            (self.camera.target - pivot + right * (side * self.camera.distance * offset)).to_array()
        };
        document.objects.push(voxy_scene::SceneObject {
            id: id.clone(),
            name: label.to_owned(),
            parent: None,
            active: true,
            translation,
            precise_translation_bits: None,
            rotation: [0., 0., 0., 1.],
            scale: [1.; 3],
            components: std::collections::BTreeMap::from([(
                "editor.model.v1".to_owned(),
                serde_json::json!(asset.0),
            )]),
        });
        if empty {
            let camera = initial.ok_or("model is outside the supported camera range")?;
            document.objects.push(voxy_scene::SceneObject {
                id: ObjectId("camera".into()),
                name: "Camera".into(),
                parent: None,
                active: true,
                translation: [0.; 3],
                precise_translation_bits: None,
                rotation: [0., 0., 0., 1.],
                scale: [1.; 3],
                components: std::collections::BTreeMap::from([(
                    "editor.camera.v1".to_owned(),
                    serde_json::to_value(camera)?,
                )]),
            });
        }
        self.available.insert(asset.clone());
        let next = self.validate_authoring_document(&document)?;
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit(document, &self.authoring.authoring_project.registry)?;
        self.restore_authoring()?;
        self.authoring.next_object_id = next;
        self.select_object_ids(&[id]);
        self.tree_scroll = self.selected.saturating_sub(3);
        self.inspector = InspectorMode::Transform;
        self.field = None;
        self.parenting = None;
        self.follow_pick = None;
        self.panel_cache = None;
        if self.catalog.snapshot(asset).is_none() {
            self.reload.insert(asset.clone());
        }
        self.update_edit_title();
        Ok(())
    }

    pub(super) fn model_insertion_notice(&self) -> Option<panels::ResourceNotice> {
        let lines = if let Some(label) = self
            .model_relink
            .as_ref()
            .and_then(|job| job.insert.as_ref())
        {
            [
                format!("Importing {label}"),
                "Checking the model and its dependencies...".into(),
                "The object will appear in the scene when ready.".into(),
            ]
        } else {
            let error = self.model_import_error.as_ref()?;
            [
                "Model import failed".into(),
                error.chars().take(100).collect(),
                "Try another file, or press Esc to dismiss.".into(),
            ]
        };
        Some(panels::ResourceNotice {
            lines,
            retry: false,
            relink: false,
            editing: false,
            recovery: false,
            discard_recovery: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_prefab_tests::Temp;
    use std::fs;

    fn complete(app: &mut App) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.model_relink.is_some() || app.retired_model_relink.is_some() {
            app.tick().unwrap();
            assert!(Instant::now() < deadline, "stuck model import");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn external_model_binds_once_places_twice_and_exports_without_sources() {
        let temp = Temp::new();
        let root = temp.0.join("project");
        let proj = crate::project::create(&root, "Import").unwrap();
        let font = root.join("fonts/axis.ttf");
        let initial_font = fs::read(&font).unwrap();
        let file = temp.0.join("Тест модели.obj");
        let data = "v 0 0 0\nv 0 1 0\nv 1 0 0\nf 1 2 3\n";
        fs::write(&file, data).unwrap();
        let mut app = App::from_project(&proj).unwrap();
        for count in 1..=2 {
            app.add_model(ModelInput::File(file.clone())).unwrap();
            assert!(app.add_model(ModelInput::Cube).is_err());
            assert!(app.toggle_play().is_err());
            assert!(app.save_authoring().is_err());
            assert!(app.preserve_changes_on_close().is_err());
            complete(&mut app);
            assert_eq!(app.model_import_error, None);
            assert_eq!(app.instances.len(), count + 1);
            let doc = app.authoring_document().unwrap();
            assert_eq!(doc.objects[1].name, "Camera");
            assert_eq!(
                doc.objects
                    .iter()
                    .filter(|o| o.components.contains_key("editor.model.v1"))
                    .count(),
                count
            );
            assert_eq!(doc.objects[app.selected].name, "Тест модели");
            if count == 2 {
                assert_ne!(doc.objects[0].translation, doc.objects[2].translation);
            }
            let bindings =
                import::manifest_locations(&fs::read(root.join("assets.json")).unwrap()).unwrap();
            assert_eq!(bindings.bindings().count(), 2);
            assert!(
                bindings
                    .bindings()
                    .any(|(id, file)| { id.0 == "interface" && file.as_str() == "fonts/axis.ttf" })
            );
            assert_eq!(fs::read(&font).unwrap(), initial_font);
            let mut models = bindings.bindings().filter(|(id, _)| id.0 != "interface");
            let (id, source) = models.next().unwrap();
            assert!(models.next().is_none());
            assert!(
                doc.objects
                    .iter()
                    .filter_map(|o| o.components.get("editor.model.v1"))
                    .all(|model| model.as_str() == Some(id.0.as_str()))
            );
            assert_eq!(
                fs::read_to_string(root.join(source.as_str())).unwrap(),
                data
            );
        }
        fs::remove_file(file).unwrap();
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.instances.len(), 2);
        app.edit_key(KeyCode::KeyY).unwrap();
        assert_eq!(app.instances.len(), 3);
        app.save_authoring().unwrap();
        let scene = app.authoring_document().unwrap();
        app.stop_workers().unwrap();

        let mut reopened = App::from_project(&proj).unwrap();
        assert_eq!(reopened.authoring_document().unwrap(), scene);
        reopened.stop_workers().unwrap();
        let package = temp.0.join("imported.vpak");
        export_project_package(&proj, &package).unwrap();
        fs::remove_dir_all(root).unwrap();
        run_packaged_game(&package, ViewportMode::GameCheck).unwrap();
    }

    #[test]
    fn builtin_cube_is_a_normal_model_and_recovers_without_manual_save() {
        let temp = Temp::new();
        let proj = crate::project::create(&temp.0.join("proj"), "Cube").unwrap();
        let mut app = App::from_project(&proj).unwrap();
        app.panel_action(panels::Action::FirstObject).unwrap();
        complete(&mut app);
        assert_eq!(app.model_import_error, None);
        let doc = app.authoring_document().unwrap();
        assert_eq!(doc.objects[0].name, "Cube");
        assert!(doc.objects[0].components.contains_key("editor.model.v1"));
        let view: EditorCamera =
            serde_json::from_value(doc.objects[1].components["editor.camera.v1"].clone()).unwrap();
        assert!(!view.legacy);
        assert_eq!(
            serde_json::to_value(&view).unwrap(),
            serde_json::to_value(&app.camera).unwrap()
        );
        for size in [glam::Vec2::new(1280., 800.), glam::Vec2::new(1920., 1080.)] {
            let matrix = view.matrix(size).unwrap();
            for x in [-0.5, 0.5] {
                for y in [-0.5, 0.5] {
                    for z in [-0.5, 0.5] {
                        let p = matrix.project_point3(Vec3::new(x, y, z));
                        assert!(
                            p.x.abs() < 0.55 && p.y.abs() < 0.9 && (0.0..1.0).contains(&p.z),
                            "{p:?}"
                        );
                    }
                }
            }
        }
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert!(app.authoring_document().unwrap().objects.is_empty());
        app.edit_key(KeyCode::KeyY).unwrap();
        assert_eq!(app.authoring_document().unwrap(), doc);
        app.preserve_changes_on_close().unwrap();
        app.stop_workers().unwrap();
        let mut reopened = App::from_project(&proj).unwrap();
        reopened.recover_autosave().unwrap();
        assert_eq!(reopened.authoring_document().unwrap(), doc);
        reopened.save_authoring().unwrap();
        reopened.stop_workers().unwrap();
        export_project_package(&proj, &temp.0.join("cube.vpak")).unwrap();
    }

    #[test]
    fn failed_import_preserves_selection_history_and_project_files() {
        let temp = Temp::new();
        let root = temp.0.join("game");
        let proj = crate::project::create(&root, "BadModel").unwrap();
        let mut app = App::from_project(&proj).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        let before = app.authoring_document().unwrap();
        let selection = app.selected_indices();
        let token = app.authoring.history.as_ref().unwrap().change_token();
        let manifest = fs::read(root.join("assets.json")).unwrap();
        for path in ["corrupt.glb", "invalid.gltf", "invalid.txt", "absent.obj"] {
            let file = temp.0.join(path);
            if path != "absent.obj" {
                fs::write(&file, "no geometry").unwrap();
            }
            app.add_model(ModelInput::File(file)).unwrap();
            complete(&mut app);
            assert!(app.model_import_error.is_some());
            assert_eq!(app.authoring_document().unwrap(), before);
            assert_eq!(
                app.authoring.history.as_ref().unwrap().change_token(),
                token
            );
            assert_eq!(app.selected_indices(), selection);
            assert_eq!(fs::read(root.join("assets.json")).unwrap(), manifest);
            assert!(
                !fs::read_dir(&root)
                    .unwrap()
                    .flatten()
                    .any(|f| f.file_name().to_string_lossy().ends_with(".glb"))
            );
        }
        app.edit_key(KeyCode::Escape).unwrap();
        assert!(app.model_import_error.is_none());
        app.stop_workers().unwrap();
    }

    #[test]
    fn cancelling_a_queued_insertion_never_publishes_its_source() {
        let temp = Temp::new();
        let root = temp.0.join("project");
        let proj = crate::project::create(&root, "Cancel").unwrap();
        let manifest = fs::read(root.join("assets.json")).unwrap();
        let mut app = App::from_project(&proj).unwrap();
        app.add_model(ModelInput::Cube).unwrap();
        app.stop_workers().unwrap();
        assert_eq!(fs::read(root.join("assets.json")).unwrap(), manifest);
        assert!(
            !fs::read_dir(&root)
                .unwrap()
                .flatten()
                .any(|f| f.file_name().to_string_lossy().ends_with(".glb"))
        );
    }
}
