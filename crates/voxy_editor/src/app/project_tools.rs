//! Mouse and keyboard actions use the same transforms and history.
use crate::{App, EditorCamera, InspectorMode, panels::Tool};
use winit::keyboard::KeyCode;

impl App {
    pub(super) fn project_tool(&mut self, tool: Tool) -> Result<(), Box<dyn std::error::Error>> {
        if self.standalone || self.play.playing.is_some() || self.editor_file_status().is_some() {
            return Ok(());
        }
        if tool != Tool::OpenSave {
            self.field = None;
        }
        self.panel_cache = None;
        match tool {
            Tool::Mode(mode) => {
                self.gizmo_mode = mode;
                self.inspector = InspectorMode::Transform;
            }
            Tool::Snap => self.gizmo_snap.enabled = !self.gizmo_snap.enabled,
            Tool::Grid => self.grid_visible = !self.grid_visible,
            Tool::Navmesh => self.navmesh_visible = !self.navmesh_visible,
            Tool::Projection => return self.edit_key(KeyCode::F7),
            Tool::Frame => return self.edit_key(KeyCode::KeyF),
            Tool::Material => return self.edit_key(KeyCode::KeyM),
            Tool::Lighting(action) => return self.lighting_command(action),
            Tool::Light => {
                self.edit_key(KeyCode::KeyL)?;
                self.inspector = if let Some(node) = self.instances.get(self.selected)
                    && self
                        .scene
                        .component::<crate::DirectionalLight>(*node)?
                        .is_some()
                {
                    InspectorMode::Lighting
                } else {
                    InspectorMode::Transform
                };
            }
            Tool::Transform => self.inspector = InspectorMode::Transform,
            Tool::Components => self.inspector = InspectorMode::Registry(0),
            Tool::StoreView => self.store_current_view()?,
            Tool::OpenSave => self.choose_saved_game()?,
            Tool::Undo => self.history_key(KeyCode::KeyZ)?,
            Tool::Redo => self.history_key(KeyCode::KeyY)?,
            #[cfg(feature = "project-browser")]
            Tool::AnimationGraph => self.open_animation_graph(),
            #[cfg(feature = "project-browser")]
            Tool::BindGraph => self.choose_graph_binding(),
            #[cfg(feature = "project-browser")]
            Tool::RemoveGraph => self.change_graph_binding(None),
        }
        Ok(())
    }

    /// Updating a camera must not remove another view, move a follow rig or
    /// replace its binding just because a different mesh is selected.
    fn store_current_view(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let active = self
            .scene
            .active_components::<EditorCamera>()
            .next()
            .map(|(node, _)| node);
        let owner = active
            .or_else(|| self.instances.get(self.selected).copied())
            .ok_or("select a camera owner")?;
        if !self.camera.valid() {
            return Err("invalid viewport camera".into());
        }
        self.scene.insert_component(owner, self.camera.clone())?;
        self.commit_authoring()?;
        self.update_edit_title();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{gizmo::GizmoMode, panels::Action, project_prefab_tests::Temp};
    use voxy_scene::FogVolume;

    fn field_project(temp: &Temp) -> App {
        let project = crate::project::create(&temp.0.join("fields"), "Fields").unwrap();
        let mut app = App::from_project(&project).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        app.save_authoring().unwrap();
        app
    }

    #[test]
    fn inspector_draft_saves_typed_values_with_a_single_click_or_key() {
        for pointer in [true, false] {
            let temp = Temp::new();
            let mut app = field_project(&temp);
            app.panel_action(Action::Field(0)).unwrap();
            app.field_key(KeyCode::Digit7, Some("-1.75")).unwrap();
            if pointer {
                app.panel_action(Action::Save).unwrap();
            } else {
                app.authoring_input_key(KeyCode::F5, None).unwrap();
            }
            assert!(app.field.is_none());
            assert!(app.scene_matches_save());
            app.load_authoring().unwrap();
            assert_eq!(
                app.authoring_document().unwrap().objects[0].translation[0].to_bits(),
                (-1.75_f32).to_bits()
            );
            app.stop_workers().unwrap();
        }
    }

    #[test]
    fn inspector_draft_rejects_invalid_values_before_saving_or_starting_play() {
        let temp = Temp::new();
        let mut app = field_project(&temp);
        let path = temp.0.join("fields/main.scene.json");
        let before = std::fs::read(&path).unwrap();
        let pose = app.authoring_document().unwrap();
        app.panel_action(Action::Field(0)).unwrap();
        app.field_key(KeyCode::Digit1, Some("1e")).unwrap();
        for action in [Action::Save, Action::Play] {
            assert!(app.panel_action(action).is_err());
            assert_eq!(app.field, Some((0, "1e".to_string())));
            assert!(app.play.playing.is_none());
            assert_eq!(app.authoring_document().unwrap(), pose);
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
        app.field_key(KeyCode::Escape, None).unwrap();
        app.stop_workers().unwrap();
    }

    #[test]
    fn inspector_draft_reload_updates_save_indicator_and_keeps_undo_history() {
        let temp = Temp::new();
        let mut app = field_project(&temp);
        let path = temp.0.join("fields/main.scene.json");
        let mut document: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        document["objects"][0]["name"] = serde_json::json!("New disk version");
        std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
        app.panel_action(Action::Load).unwrap();
        app.poll_autosave();
        assert!(app.scene_matches_save());
        assert_eq!(
            app.authoring_document().unwrap().objects[0].name,
            "New disk version"
        );
        app.panel_action(Action::Tool(Tool::Undo)).unwrap();
        app.poll_autosave();
        assert!(!app.scene_matches_save());
        app.panel_action(Action::Tool(Tool::Redo)).unwrap();
        app.poll_autosave();
        assert!(app.scene_matches_save());
        app.stop_workers().unwrap();
    }

    #[test]
    fn fog_inspector_round_trips_without_adding_a_material() {
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("fog"), "Fog").unwrap();
        let mut app = App::from_project(&project).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        let owner = app.instances[0];
        app.scene
            .insert_component(owner, FogVolume::default())
            .unwrap();
        app.commit_authoring().unwrap();
        let before = app.authoring_document().unwrap();
        app.panel_action(Action::Tool(Tool::Material)).unwrap();
        assert_eq!(app.inspector, InspectorMode::Material);
        assert_eq!(app.authoring_document().unwrap(), before);
        app.field = Some((7, "4.5".into()));
        assert!(app.field_key(KeyCode::Enter, None).is_err());
        assert_eq!(app.authoring_document().unwrap(), before);
        app.field = Some((7, "47".into()));
        app.field_key(KeyCode::Enter, None).unwrap();
        app.panel_action(Action::ColorPreset(1)).unwrap();
        let doc = app.authoring_document().unwrap();
        let object = &doc.objects[0];
        assert!(!object.components.contains_key("editor.material.v1"));
        let fields = crate::fog_fields::values(object);
        assert_eq!(fields[5], ("Albedo".into(), 0.25));
        assert_eq!(fields[7], ("Samples".into(), 47.0));
        app.edit_key(KeyCode::KeyZ).unwrap();
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), before);
        app.stop_workers().unwrap();
    }

    #[test]
    fn viewing_tools_do_not_edit_the_scene_until_the_view_is_stored() {
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("views"), "Views").unwrap();
        let mut app = App::from_project(&project).unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        app.scene
            .insert_component(app.instances[0], EditorCamera::default())
            .unwrap();
        app.commit_authoring().unwrap();
        app.edit_key(KeyCode::KeyD).unwrap();
        let second = app.instances[1];
        let mut second_camera = EditorCamera::default();
        second_camera.yaw = 0.42;
        app.scene.insert_component(second, second_camera).unwrap();
        app.commit_authoring().unwrap();
        app.selected = 1;
        let before = app.authoring_document().unwrap();
        for tool in [
            Tool::Mode(GizmoMode::Rotate),
            Tool::Snap,
            Tool::Grid,
            Tool::Navmesh,
        ] {
            app.panel_action(Action::Tool(tool)).unwrap();
        }
        assert_eq!(app.gizmo_mode, GizmoMode::Rotate);
        assert!(app.gizmo_snap.enabled);
        assert!(!app.grid_visible);
        assert!(app.navmesh_visible);
        assert_eq!(app.authoring_document().unwrap(), before);
        app.camera.yaw = 0.87;
        app.panel_action(Action::Tool(Tool::StoreView)).unwrap();
        let after = app.authoring_document().unwrap();
        assert_eq!(after.objects[1], before.objects[1]);
        assert_eq!(
            after.objects[0].components["editor.camera.v1"],
            serde_json::to_value(&app.camera).unwrap()
        );
        app.edit_key(KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), before);
        app.stop_workers().unwrap();
    }
}
