//! Inspector panels: panel documents, keys, actions and field editing.
//!
//! Methods of [`App`] split out of lib.rs (plan step C4); they keep the same
//! bodies and private access through `crate::*`.

use crate::*;

impl App {
    /// A game uses its complete logical viewport, including edge controls.
    /// Profiling and explicit file operations can temporarily bring the panels back.
    pub(crate) fn editor_panels_visible(&self) -> bool {
        !self.standalone
            && self.panels.is_some()
            && (self.play.playing.is_none()
                || self.fog_issue().is_some()
                || self.inspector == InspectorMode::Profiler
                || self.snapshot_draft.is_some()
                || self.snapshot_error.is_some()
                || self.editor_file_status().is_some())
    }

    pub(crate) fn toggle_profiler(&mut self) {
        // A gesture begun before the rails move cannot activate a different widget.
        let _ = self.finish_lighting_color_drag(false);
        self.game_ui_input.cancel();
        self.game_ui_drag = false;
        self.touch_points.clear();
        self.touch_scroll = None;
        self.touch_pan_last = None;
        self.touch_pinch_last = None;
        self.inspector = if self.inspector == InspectorMode::Profiler {
            self.play_inspector_return
                .take()
                .unwrap_or(InspectorMode::Transform)
        } else {
            self.play_inspector_return = self.play.playing.is_some().then_some(self.inspector);
            InspectorMode::Profiler
        };
        if let Some(panels) = self.panels.as_mut() {
            panels.invalidate_presentation();
        }
        self.field = None;
        self.panel_cache = None;
        self.update_edit_title();
    }

    // Do not carry captured activation between authoring and runtime sessions.
    pub(crate) fn clear_panel_interactions(&mut self) {
        let _ = self.finish_lighting_color_drag(false);
        self.inspected_node = None;
        self.play_tree_scroll = 0;
        if let Some(previous) = self.play_inspector_return.take() {
            self.inspector = previous;
        }
        self.panel_cache = None;
        self.authoring.preview_seek = None;
        if let Some(panels) = &mut self.panels {
            panels.invalidate_presentation();
            if panels.hierarchy_search.take().is_some() {
                self.tree_scroll = 0;
                self.panel_cache = None;
            }
        }
        self.field = None;
        self.model_relink_draft = None;
        self.parenting = None;
        self.follow_pick = None;
    }

    pub(crate) fn panel_document(&self) -> Result<SceneDocument, Box<dyn std::error::Error>> {
        if let Some(draft) = &self.retarget_draft {
            return Ok(draft.document.clone());
        }
        if self.play.playing.is_some()
            && self.active_play_scene == self.startup_scene_rel
            && let Some(history) = &self.authoring.history
            && history
                .current()
                .objects
                .iter()
                .map(|o| &o.id)
                .eq(self.object_ids.iter())
        {
            let mut document = history.current().clone();
            for (object, &node) in document.objects.iter_mut().zip(&self.instances) {
                object.active = self.scene.active_self(node)?;
                self.scene.name(node)?.clone_into(&mut object.name);
            }
            return Ok(document);
        }
        // After a transition the undo history intentionally still owns the
        // starting scene. Its indices and component names cannot identify the
        // new graph. Capture the active graph without changing that history.
        Ok(self.authoring_document()?)
    }

    pub(crate) fn panel_target(
        &mut self,
        point: Vec2,
    ) -> Result<Option<panels::Action>, Box<dyn std::error::Error>> {
        let Some(panels) = &self.panels else {
            return Ok(None);
        };
        let context_matches =
            if self.play.playing.is_some() && self.inspector == InspectorMode::Profiler {
                panels
                    .focus
                    .matches_play_tree(&self.object_ids, self.inspected_index())
            } else {
                panels
                    .focus
                    .matches_context(&self.panel_document()?, self.selected, self.inspector)
            };
        let panels = self.panels.as_mut().ok_or("missing panels")?;
        if !context_matches {
            panels.focus.cancel();
            self.panel_cache = None;
            return Ok(None);
        }
        let action = panels.hit(point);
        panels.focus.pointer(action)?;
        if action == Some(panels::Action::PreviewSeek) {
            let rect = panels
                .regions
                .iter()
                .find(|(_, action)| *action == panels::Action::PreviewSeek)
                .ok_or("missing preview seek region")?
                .0;
            return Ok(Some(panels::Action::PreviewPhase(f64::from(
                ((point.x - rect[0]) / rect[2]).clamp(0., 1.),
            ))));
        }
        if let Some(action) = panels.lighting_color_drag_target(action, point)? {
            return Ok(Some(action));
        }
        Ok(action)
    }

    pub(crate) fn panel_key(
        &mut self,
        key: KeyCode,
        state: ElementState,
        repeat: bool,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if self.standalone
            || self.play.playing.is_some()
            || self.field.is_some()
            || self.model_relink_draft.is_some()
            || self
                .panels
                .as_ref()
                .is_some_and(|panels| panels.hierarchy_search.is_some())
            || !matches!(key, KeyCode::Tab | KeyCode::Enter | KeyCode::Space)
            || self.panels.is_none()
        {
            return Ok(false);
        }
        let document = self.panel_document()?;
        let panels = self.panels.as_mut().ok_or("missing panels")?;
        if !panels
            .focus
            .matches_context(&document, self.selected, self.inspector)
        {
            panels.focus.cancel();
            // The next frame rebuilds geometry and targets; stale indices cannot
            // dispatch before that frame after a shortcut changes the hierarchy.
            self.panel_cache = None;
            return Ok(true);
        }
        if !panels.input_ready() {
            panels.focus.cancel();
            return Ok(true);
        }
        let action = match key {
            KeyCode::Tab => {
                if state == ElementState::Pressed && !repeat {
                    panels.focus.traverse(self.modifiers.shift_key());
                }
                None
            }
            KeyCode::Enter | KeyCode::Space => panels.focus.activate(
                if key == KeyCode::Enter { 1 } else { 2 },
                state == ElementState::Pressed,
                repeat,
            ),
            _ => None,
        };
        if let Some(action) = action {
            self.panel_action(action)?;
        }
        Ok(true)
    }

    pub(crate) fn authoring_input_key(
        &mut self,
        key: KeyCode,
        text: Option<&str>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.snapshot_draft.is_some() {
            return Ok(self.snapshot_path_key(key, text)?);
        }
        if self.snapshot_shortcut(key)? {
            return Ok(());
        }
        if self.snapshot_escape(key) {
            return Ok(());
        }
        if self.play.playing.is_none()
            && key != KeyCode::Escape
            && self
                .panels
                .as_ref()
                .is_some_and(|panels| !panels.input_ready())
        {
            if self.trace.enabled {
                println!(
                    "EDITOR KEY REJECTED frames={} key={key:?} reason=panels-not-presented",
                    self.frames
                );
            }
            return Ok(());
        }
        if let Some(panels) = &mut self.panels
            && let Some(query) = &mut panels.hierarchy_search
        {
            match key {
                KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter => {
                    panels.hierarchy_search = None;
                }
                KeyCode::Backspace => {
                    query.pop();
                }
                _ => {
                    if let Some(text) = text {
                        query.extend(
                            text.chars()
                                .filter(|ch| !ch.is_control())
                                .take(128usize.saturating_sub(query.chars().count())),
                        );
                    }
                }
            }
            self.tree_scroll = 0;
            self.panel_cache = None;
            return Ok(());
        }
        if self.model_relink_draft.is_some() {
            self.model_relink_key(key, text);
            Ok(())
        } else if self.field.is_some() {
            match key {
                KeyCode::F5 => self.panel_action(panels::Action::Save),
                KeyCode::F6 => self.panel_action(panels::Action::Play),
                _ => self.field_key(key, text),
            }
        } else {
            self.edit_key(key)
        }
    }

    fn toggle_fullscreen(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        let fullscreen = window.fullscreen().is_none();
        window.set_fullscreen(fullscreen.then_some(winit::window::Fullscreen::Borderless(None)));
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(crate) fn edit_key(&mut self, key: KeyCode) -> Result<(), Box<dyn std::error::Error>> {
        if key == KeyCode::Escape && self.model_import_error.take().is_some() {
            self.panel_cache = None;
            return Ok(());
        }
        if self.inserting_model() && matches!(key, KeyCode::F9 | KeyCode::F5) {
            return Err("finish importing the model before saving or reloading".into());
        }
        if self.retarget_draft.is_some() {
            if key == KeyCode::Escape {
                self.cancel_retarget();
                return Ok(());
            }
            return Err("apply or cancel the retarget profile edit first".into());
        }
        if self.standalone {
            return Ok(());
        }
        if key == KeyCode::PrintScreen {
            self.request_screenshot();
            return Ok(());
        }
        if self.trace.enabled {
            println!("EDITOR KEY frames={} key={key:?}", self.frames);
        }
        self.trace.pending = true;
        self.trace.last_outcome = None;
        if self.follow_pick.take().is_some() {
            self.panel_cache = None;
        }
        self.finish_drag(false)?;
        if key == KeyCode::KeyH && self.play.playing.is_none() {
            return self.expand_model();
        }
        if key == KeyCode::F10 {
            let enabled = !self.msaa4;
            if let Some(graphics) = &mut self.graphics {
                if enabled {
                    pollster::block_on(graphics.renderer.enable_msaa4(&graphics.device))?;
                    if let Some(host) = &mut graphics.host {
                        host.enable_msaa4()?;
                    }
                } else if let Some(host) = &mut graphics.host {
                    host.disable_msaa4();
                }
            }
            self.msaa4 = enabled;
            if let Some(panels) = &mut self.panels {
                panels.invalidate_presentation();
            }
            self.update_edit_title();
            return Ok(());
        }
        if key == KeyCode::F4 && self.play.playing.is_none() {
            self.camera_drag = None;
            if self.secondary_camera.take().is_none() {
                let mut other = self.camera.clone();
                other.legacy = false;
                other.perspective = !self.camera.perspective;
                self.secondary_camera = Some(other);
            }
            self.active_view = 0;
            if let Some(graphics) = &mut self.graphics {
                graphics.lod_history.clear();
                graphics.whole_part_transforms.clear();
            }
            if let Some(panels) = &mut self.panels {
                panels.invalidate_presentation();
            }
            self.update_edit_title();
            return Ok(());
        }
        if key == KeyCode::F7 {
            self.camera.legacy = false;
            self.camera.perspective = !self.camera.perspective;
            return Ok(());
        }
        if key == KeyCode::F8 {
            self.camera = camera::ViewportCamera::default();
            return Ok(());
        }
        if key == KeyCode::KeyF {
            return self.focus_displayed_model();
        }
        if key == KeyCode::F3 {
            self.toggle_profiler();
            return Ok(());
        }
        if key == KeyCode::F6 {
            if self.play.playing.is_none() {
                super::decals::validate_scene(&self.scene)?;
            }
            return self.toggle_play();
        }
        if self.play.playing.is_some() {
            return Ok(());
        }
        if key == KeyCode::KeyU && !self.modifiers.control_key() && !self.modifiers.super_key() {
            return self.panel_action(panels::Action::GameUi(ui_design::Command::Toggle));
        }
        if self.handle_selection_and_gizmo_shortcut(key)? {
            return Ok(());
        }
        match key {
            KeyCode::F5 if self.inspector == InspectorMode::ImportSettings => {
                return self.save_audio_settings();
            }
            KeyCode::F9 if self.inspector == InspectorMode::ImportSettings => {
                return self.open_audio_settings();
            }
            KeyCode::F5 => {
                super::decals::validate_scene(&self.scene)?;
                return self.save_authoring();
            }
            KeyCode::F9 => return self.load_authoring(),
            KeyCode::F11 => return self.recover_autosave(),
            KeyCode::F12 => {
                self.toggle_fullscreen();
                return Ok(());
            }
            _ => {}
        }
        if key == KeyCode::Escape {
            self.parenting = None;
            return Ok(());
        }
        if matches!(key, KeyCode::KeyZ | KeyCode::KeyY) {
            self.parenting = None;
            return self.history_key(key);
        }
        if key != KeyCode::KeyP {
            self.parenting = None;
        }
        let node = self.instances.get(self.selected).copied();
        if node.is_none() && key != KeyCode::KeyD {
            return Ok(());
        }
        match key {
            KeyCode::KeyG => {
                let node = node.ok_or("missing selected node")?;
                let owners: Vec<_> = self
                    .scene
                    .components::<EditorCamera>()
                    .map(|(owner, _)| owner)
                    .collect();
                for owner in &owners {
                    if *owner != node
                        && self
                            .scene
                            .component::<voxy_gameplay::FollowCamera>(*owner)?
                            .is_some()
                    {
                        return Err(
                            "remove the other follow camera before replacing its view".into()
                        );
                    }
                }
                for owner in owners {
                    self.scene.remove_component::<EditorCamera>(owner)?;
                }
                self.scene.insert_component(node, self.camera.clone())?;
            }
            KeyCode::KeyM => {
                self.inspector = if self.inspector == InspectorMode::Material {
                    InspectorMode::Transform
                } else {
                    InspectorMode::Material
                };
                self.field = None;
                if self.inspector == InspectorMode::Material
                    && let Some(node) = node
                    && self.scene.component::<SceneMaterial>(node)?.is_none()
                    && self.scene.component::<DirectionalLight>(node)?.is_none()
                    && self
                        .scene
                        .component::<voxy_scene::FogVolume>(node)?
                        .is_none()
                {
                    self.scene
                        .insert_component(node, SceneMaterial::default())?;
                } else {
                    return Ok(());
                }
            }
            KeyCode::KeyL => {
                let node = node.ok_or("missing selected node")?;
                if self.scene.component::<DirectionalLight>(node)?.is_some() {
                    if self
                        .scene
                        .component::<crate::DirectionalShadow>(node)?
                        .is_some()
                    {
                        return Err(
                            "remove the shadow map in Lighting before removing this light".into(),
                        );
                    }
                    self.scene.remove_component::<DirectionalLight>(node)?;
                    if self.inspector == InspectorMode::Lighting {
                        self.inspector = InspectorMode::Transform;
                    }
                } else {
                    self.scene
                        .insert_component(node, DirectionalLight::default())?;
                }
            }
            KeyCode::KeyI => {
                self.inspector = if self.inspector == InspectorMode::Physics {
                    InspectorMode::Transform
                } else {
                    InspectorMode::Physics
                };
                self.field = None;
                return Ok(());
            }
            KeyCode::KeyC => {
                let node = node.ok_or("missing selected node")?;
                if self.scene.component::<CharacterBody>(node)?.is_some() {
                    self.scene
                        .remove_component::<voxy_gameplay::NpcDestination>(node)?;
                    self.scene
                        .remove_component::<voxy_gameplay::NpcRoute>(node)?;
                    self.scene.remove_component::<CharacterBody>(node)?;
                } else {
                    self.scene.remove_component::<BoxCollider>(node)?;
                    self.scene
                        .insert_component(node, CharacterBody::default())?;
                }
            }
            KeyCode::KeyB => {
                let node = node.ok_or("missing selected node")?;
                if self.scene.component::<BoxCollider>(node)?.is_some() {
                    self.scene.remove_component::<BoxCollider>(node)?;
                } else {
                    self.scene
                        .remove_component::<voxy_gameplay::NpcDestination>(node)?;
                    self.scene
                        .remove_component::<voxy_gameplay::NpcRoute>(node)?;
                    self.scene.remove_component::<CharacterBody>(node)?;
                    self.scene.insert_component(node, BoxCollider::default())?;
                }
            }
            KeyCode::KeyP => return self.panel_action(panels::Action::Parent),
            KeyCode::KeyA => {
                self.toggle_selected_active()?;
            }
            KeyCode::KeyR => {
                if let Some(node) = node {
                    self.scene.remove_component::<ModelPart>(node)?;
                }
                let node = node.ok_or("missing selected node")?;
                let current = &self
                    .scene
                    .component::<ModelInstance>(node)?
                    .ok_or("missing model")?
                    .asset;
                let next = self
                    .available
                    .range((
                        std::ops::Bound::Excluded(current),
                        std::ops::Bound::Unbounded,
                    ))
                    .next()
                    .or_else(|| self.available.first())
                    .ok_or("empty resources")?
                    .clone();
                self.scene.insert_component(
                    node,
                    ModelInstance {
                        asset: next.clone(),
                    },
                )?;
                if self.catalog.snapshot(&next).is_none() {
                    self.reload.insert(next);
                }
            }
            KeyCode::KeyD => return self.duplicate_or_create(node),
            KeyCode::Delete | KeyCode::Backspace => {
                return self.delete_selected_subtrees();
            }
            KeyCode::Tab => self.select_only((self.selected + 1) % self.instances.len()),
            KeyCode::ArrowLeft => self.nudge_selected_roots(Vec3::new(-0.05, 0.0, 0.0))?,
            KeyCode::ArrowRight => self.nudge_selected_roots(Vec3::new(0.05, 0.0, 0.0))?,
            KeyCode::ArrowUp => self.nudge_selected_roots(Vec3::new(0.0, 0.05, 0.0))?,
            KeyCode::ArrowDown => self.nudge_selected_roots(Vec3::new(0.0, -0.05, 0.0))?,
            _ => return Ok(()),
        }
        if key != KeyCode::Tab {
            self.commit_authoring()?;
        }
        self.update_edit_title();
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(crate) fn panel_action(
        &mut self,
        action: panels::Action,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_some()
            && let panels::Action::Select(index) = action
        {
            if self.inspector == InspectorMode::Profiler {
                self.inspected_node = self.instances.get(index).copied();
                self.panel_cache = None;
            }
            return Ok(());
        }
        if action == panels::Action::RunBuiltGame {
            self.run_built_game();
            return Ok(());
        }
        if action == panels::Action::BuildGame {
            self.start_project_build();
            return Ok(());
        }
        if action == panels::Action::CancelLoad {
            self.cancel_editor_file_load();
            self.panel_cache = None;
            return Ok(());
        }
        // A presented panel action may outlive the state that admitted it.
        // Validate retry before finishing drags or clearing any authoring draft.
        if action == panels::Action::RetryModel && !self.can_retry_selected_model() {
            return Err("model import retry unavailable in the current editor state".into());
        }
        if self.retarget_draft.is_some()
            && !matches!(
                action,
                panels::Action::Field(_)
                    | panels::Action::ComponentPage(_)
                    | panels::Action::RetargetApply
                    | panels::Action::RetargetCancel
                    | panels::Action::RetargetRemove
                    | panels::Action::RetargetPair(_)
                    | panels::Action::RetargetDeletePair(_)
                    | panels::Action::RetargetBones(_)
                    | panels::Action::RetargetBone(_)
                    | panels::Action::RetargetBonePage(_)
                    | panels::Action::RetargetBoneClose
            )
        {
            return Err("apply or cancel the retarget profile edit first".into());
        }
        if self.designing_ui()
            && let Some((index, _)) = &self.field
        {
            if action == panels::Action::Field(*index) {
                return Ok(());
            }
            self.commit_ui_field()?;
        }
        if matches!(action, panels::Action::Save | panels::Action::Play) {
            if self.model_relink_draft.is_some() {
                return Err("Finish or cancel source relinking before continuing".into());
            }
            // Enter and the project commands share field validation. Never clear
            // an invalid value or start Play with the previous transform.
            if self
                .field
                .as_ref()
                .is_some_and(|(_, text)| !text.is_empty())
            {
                self.field_key(KeyCode::Enter, None)?;
                if self.field.is_some() {
                    return Err("Finish the inspector edit before continuing".into());
                }
            }
        }
        if !matches!(action, panels::Action::LightingColorDrag(..)) {
            self.finish_drag(false)?;
        }
        self.trace.pending = true;
        self.trace.last_outcome = None;
        self.field = None;
        self.model_relink_draft = None;
        self.component_edit = None;
        if !matches!(action, panels::Action::Select(_) | panels::Action::Parent) {
            self.parenting = None;
        }
        if !matches!(
            action,
            panels::Action::FollowTarget(_)
                | panels::Action::FollowCamera(_)
                | panels::Action::FollowTargetChoice(_)
                | panels::Action::Joint(_)
                | panels::Action::JointTarget(_)
        ) {
            self.follow_pick = None;
        }
        if self.play.playing.is_some() && !action.enabled_during_play() {
            return Ok(());
        }
        if let Some(panels) = &mut self.panels {
            if action == panels::Action::SearchHierarchy {
                panels.hierarchy_search.get_or_insert_with(String::new);
                self.tree_scroll = 0;
                self.panel_cache = None;
                return Ok(());
            }
            if panels.hierarchy_search.take().is_some() {
                self.tree_scroll = 0;
                self.panel_cache = None;
            }
        }
        if let Some(result) = self.panel_lighting_action(action) {
            return result;
        }
        match action {
            panels::Action::SearchHierarchy => Ok(()),
            panels::Action::GameUi(command) => self.ui_command(command),
            panels::Action::Tool(tool) => self.project_tool(tool),
            panels::Action::FollowCamera(token) => {
                self.begin_target_pick(PickPurpose::FollowCamera, token, true)
            }
            panels::Action::FollowTarget(token) => {
                self.begin_target_pick(PickPurpose::FollowCamera, token, false)
            }
            panels::Action::Joint(token) => {
                self.begin_target_pick(PickPurpose::PhysicsJoint, token, true)
            }
            panels::Action::JointTarget(token) => {
                self.begin_target_pick(PickPurpose::PhysicsJoint, token, false)
            }
            panels::Action::JointKind(token) => self.cycle_joint_kind(token),
            panels::Action::NpcDestination(token) => self.toggle_npc_destination(token),
            panels::Action::FollowTargetChoice(token) => self.choose_follow_target(token),
            panels::Action::Select(index) => {
                if index < self.instances.len() {
                    if let Some(node) = self.parenting.take() {
                        self.scene.reparent(node, Some(self.instances[index]))?;
                        self.commit_authoring()?;
                    } else if self.modifiers.shift_key() {
                        self.select_hierarchy_range(index);
                    } else if self.modifiers.super_key() || self.modifiers.control_key() {
                        self.toggle_selected_index(index);
                    } else {
                        self.select_only(index);
                    }
                    self.update_edit_title();
                }
                Ok(())
            }
            panels::Action::Field(index) if self.designing_ui() => self.begin_ui_field(index),
            panels::Action::Field(index) => {
                if matches!(self.inspector, InspectorMode::Components(_)) {
                    let document = self.panel_document()?;
                    let object = document
                        .objects
                        .get(self.selected)
                        .ok_or("missing selected object")?;
                    let field = component_fields::fields(object)?
                        .into_iter()
                        .nth(index)
                        .ok_or("missing component field")?;
                    self.component_edit =
                        Some(field.bind(object, &self.authoring.authoring_project.registry)?);
                }
                self.field = Some((index, String::new()));
                Ok(())
            }
            panels::Action::ResetField(index) => self.reset_field(index),
            panels::Action::MorphDefaults(token) => self.edit_morph_defaults(token, false),
            panels::Action::MorphResume(token) => self.edit_morph_defaults(token, true),
            panels::Action::PreviewSeek => self.preview_animation_phase(0.5, false),
            panels::Action::PreviewPhase(phase) => self.preview_animation_phase(phase, false),
            panels::Action::MarkerAdd(token) => self.edit_animation_marker(None, token),
            panels::Action::MarkerPreview(index, token) => {
                self.preview_animation_marker(index, token)
            }
            panels::Action::MarkerDelete(index, token) => {
                self.edit_animation_marker(Some(index), token)
            }
            panels::Action::FirstObject if !self.instances.is_empty() => Ok(()),
            panels::Action::FirstObject if self.build.project.is_none() => {
                self.edit_key(KeyCode::KeyD)
            }
            panels::Action::FirstObject | panels::Action::AddCube => self
                .add_model(prefab_authoring::model_insertion::ModelInput::Cube)
                .map_err(Into::into),
            panels::Action::AddDecal => self.add_decal(),
            panels::Action::TriggerDecal => self.toggle_trigger_decal(),
            #[cfg(feature = "project-browser")]
            panels::Action::ImportModel => self.choose_model(),
            panels::Action::Duplicate => self.edit_key(KeyCode::KeyD),
            panels::Action::Delete => self.edit_key(KeyCode::Delete),
            panels::Action::RecoverAutosave => self.recover_autosave(),
            panels::Action::DiscardAutosave => self.discard_autosave(),
            panels::Action::Resource => self.edit_key(KeyCode::KeyR),
            panels::Action::RetryModel => self.retry_selected_model(),
            panels::Action::RelinkModel => self.begin_model_relink_edit().map_err(Into::into),
            panels::Action::RelinkCancel => {
                self.model_relink_error = None;
                Ok(())
            }
            panels::Action::Parent => {
                if let Some(node) = self.instances.get(self.selected).copied() {
                    if self.scene.parent(node)?.is_some() {
                        self.scene.reparent(node, None)?;
                        self.commit_authoring()?;
                    } else {
                        self.parenting = Some(node);
                    }
                }
                Ok(())
            }
            panels::Action::Character => self.edit_key(KeyCode::KeyC),
            panels::Action::Collider => self.edit_key(KeyCode::KeyB),
            panels::Action::KinematicBody => {
                let node = *self
                    .instances
                    .get(self.selected)
                    .ok_or("missing selected node")?;
                if self
                    .scene
                    .component::<voxy_gameplay::KinematicBody>(node)?
                    .is_some()
                {
                    self.scene
                        .remove_component::<voxy_gameplay::KinematicBody>(node)?;
                } else {
                    if self.scene.parent(node)?.is_some()
                        || self.scene.component::<CharacterBody>(node)?.is_some()
                        || self
                            .scene
                            .component::<voxy_gameplay::LiquidBody>(node)?
                            .is_some()
                        || self
                            .scene
                            .component::<voxy_gameplay::AngularMotion>(node)?
                            .is_some()
                    {
                        return Err(
                            "a kinematic body needs an exclusively owned root transform".into()
                        );
                    }
                    if self.scene.component::<BoxCollider>(node)?.is_none() {
                        self.scene.insert_component(node, BoxCollider::default())?;
                    }
                    self.scene
                        .insert_component(node, voxy_gameplay::KinematicBody::default())?;
                }
                self.commit_authoring()
            }
            panels::Action::DynamicBody => {
                let node = *self
                    .instances
                    .get(self.selected)
                    .ok_or("missing selected node")?;
                if self
                    .scene
                    .component::<voxy_gameplay::LiquidBody>(node)?
                    .is_some()
                {
                    self.scene
                        .remove_component::<voxy_gameplay::RigidPointLoads>(node)?;
                    self.scene
                        .remove_component::<voxy_gameplay::LiquidMassDistribution>(node)?;
                    self.scene
                        .remove_component::<voxy_gameplay::LiquidBody>(node)?;
                } else {
                    if self.scene.parent(node)?.is_some()
                        || self.scene.component::<CharacterBody>(node)?.is_some()
                        || self
                            .scene
                            .component::<voxy_gameplay::AngularMotion>(node)?
                            .is_some()
                    {
                        return Err(
                            "a dynamic body needs an exclusively owned root transform".into()
                        );
                    }
                    if self.scene.component::<BoxCollider>(node)?.is_none() {
                        self.scene.insert_component(node, BoxCollider::default())?;
                    }
                    self.scene.insert_component(
                        node,
                        voxy_gameplay::LiquidBody {
                            mass_kg: 1.,
                            initial_velocity_m_s: [0.; 3],
                        },
                    )?;
                }
                self.commit_authoring()
            }
            panels::Action::Trigger => {
                let node = *self
                    .instances
                    .get(self.selected)
                    .ok_or("missing selected node")?;
                if self
                    .scene
                    .component::<voxy_gameplay::BoxTrigger>(node)?
                    .is_some()
                {
                    self.scene
                        .remove_component::<voxy_gameplay::BoxTrigger>(node)?;
                } else {
                    self.scene.insert_component(
                        node,
                        voxy_gameplay::BoxTrigger {
                            half_extents: [0.5; 3],
                        },
                    )?;
                }
                self.commit_authoring()
            }
            panels::Action::AudioSource => self.toggle_audio_source(),
            panels::Action::AudioListener => self.toggle_audio_listener(),
            panels::Action::AudioBus => self.toggle_audio_bus(),
            panels::Action::AudioReverb => self.toggle_audio_reverb(),
            panels::Action::AudioCone => self.toggle_audio_cone(),
            panels::Action::AudioSettingsLoad => self.open_audio_settings(),
            panels::Action::AudioSettingsSave => self.save_audio_settings(),
            panels::Action::PartSizes(page) => Ok(self.open_part_sizes(page)?),
            panels::Action::ColorPreset(slot) => self.apply_color_preset(slot),
            panels::Action::LightingColorSlider(_) | panels::Action::LightingColorDrag(..) => {
                Ok(())
            }
            panels::Action::LocomotionToggle => self.toggle_locomotion_fsm(),
            panels::Action::ClipPick(index) => self.open_clip_picker(index),
            panels::Action::RetargetBones(index) => self.open_retarget_bones(index),
            panels::Action::RetargetBone(index) => self.choose_retarget_bone(index),
            panels::Action::RetargetBonePage(forward) => self.retarget_bone_page(forward),
            panels::Action::RetargetBoneClose => {
                self.retarget_picker = None;
                self.panel_cache = None;
                Ok(())
            }
            panels::Action::Retarget => self.begin_retarget(),
            panels::Action::RetargetApply => self.apply_retarget(),
            panels::Action::RetargetCancel => {
                self.cancel_retarget();
                Ok(())
            }
            panels::Action::RetargetPair(add) => self.retarget_pair(add),
            panels::Action::RetargetDeletePair(index) => self.delete_retarget_pair(index),
            panels::Action::RetargetRemove => {
                self.remove_retarget_draft()?;
                Ok(())
            }
            panels::Action::Animation => {
                if self.play.playing.is_some() {
                    return Err("stop play before editing animation".into());
                }
                let node = self
                    .instances
                    .get(self.selected)
                    .copied()
                    .ok_or("missing selected model")?;
                if self.scene.component::<ModelAnimation>(node)?.is_some() {
                    self.scene.remove_component::<ModelAnimation>(node)?;
                } else {
                    self.scene
                        .insert_component(node, ModelAnimation::default())?;
                }
                self.commit_authoring()?;
                self.inspector = InspectorMode::Components(0);
                self.field = None;
                Ok(())
            }
            panels::Action::Behavior => {
                self.inspector = match self.inspector {
                    InspectorMode::Behavior | InspectorMode::ImportSettings => InspectorMode::Audio,
                    InspectorMode::Audio => InspectorMode::Mixer,
                    InspectorMode::Mixer => InspectorMode::Components(0),
                    InspectorMode::Components(_) => InspectorMode::Collections(0, 0),
                    InspectorMode::Collections(_, _) => InspectorMode::Registry(0),
                    InspectorMode::Registry(_) => InspectorMode::Profiler,
                    InspectorMode::Profiler => InspectorMode::Transform,
                    _ => InspectorMode::Behavior,
                };
                self.field = None;
                Ok(())
            }
            panels::Action::Profiler => {
                self.toggle_profiler();
                Ok(())
            }
            panels::Action::PausePlay => self.set_play_paused(!self.play_paused),
            panels::Action::StepPlay => self.step_paused_play(),
            panels::Action::RegistryToggle(token) => self.toggle_registered_component(token),
            panels::Action::RegistryFields(token) => self.open_registered_component_fields(token),
            panels::Action::RegistryPage(forward) => {
                self.registry_page(forward);
                Ok(())
            }
            panels::Action::ComponentPage(forward) => {
                if let InspectorMode::Components(page) = self.inspector {
                    let document = self.panel_document()?;
                    let object = document
                        .objects
                        .get(self.selected)
                        .ok_or("missing selected object")?;
                    let count = component_fields::fields(object)?.len();
                    let pages = count.div_ceil(6).max(1);
                    self.inspector = InspectorMode::Components(if forward {
                        (page + 1) % pages
                    } else {
                        (page + pages - 1) % pages
                    });
                }
                Ok(())
            }
            panels::Action::CollectionChoice => self.collection_page(true, false),
            panels::Action::CollectionPage(forward) => self.collection_page(false, forward),
            panels::Action::CollectionAdd(key) => self.collection_action(key, None, None),
            panels::Action::CollectionDelete(key, item) => {
                self.collection_action(key, Some(item), None)
            }
            panels::Action::CollectionMove(key, item, forward) => {
                self.collection_action(key, Some(item), Some(forward))
            }
            panels::Action::CollectionReset(key, item) => {
                self.reset_prefab_collection_item(key, item)
            }
            panels::Action::CollectionResetOrder(key) => self.reset_prefab_collection_order(key),
            panels::Action::CollectionRestoreDeleted(key) => {
                self.restore_prefab_collection_deleted(key)
            }
            panels::Action::CollectionRestoreItem(key, item) => {
                self.restore_prefab_collection_item(key, item)
            }
            panels::Action::CollectionDeletedPage => {
                let panels = self.panels.as_mut().ok_or("missing panels")?;
                panels.deleted_page = panels.deleted_page.wrapping_add(1);
                panels.invalidate_presentation();
                self.panel_cache = None;
                Ok(())
            }
            panels::Action::Motion => {
                let node = *self
                    .instances
                    .get(self.selected)
                    .ok_or("missing selected node")?;
                if self
                    .scene
                    .component::<voxy_gameplay::AngularMotion>(node)?
                    .is_some()
                {
                    self.scene
                        .remove_component::<voxy_gameplay::AngularMotion>(node)?;
                } else {
                    self.scene.insert_component(
                        node,
                        voxy_gameplay::AngularMotion {
                            axis: [0., 1., 0.],
                            radians_per_second: 1.,
                        },
                    )?;
                }
                self.commit_authoring()
            }
            panels::Action::Physics => self.edit_key(KeyCode::KeyI),
            panels::Action::Active => self.edit_key(KeyCode::KeyA),
            panels::Action::Play => self.edit_key(KeyCode::F6),
            panels::Action::Save => self.edit_key(KeyCode::F5),
            panels::Action::Load => self.edit_key(KeyCode::F9),
            panels::Action::CancelLoad
            | panels::Action::BuildGame
            | panels::Action::RunBuiltGame => unreachable!(),
            panels::Action::RevertPrefab => self.revert_prefab(),
            panels::Action::ApplyPrefab => self.apply_prefab(),
            panels::Action::PlacePrefab => self.place_prefab(),
            panels::Action::CreatePrefab => self.create_prefab_from_selection(),
            panels::Action::PrefabChoice => {
                self.authoring.prefab_assets = self.authoring.authoring_project.prefabs()?;
                if !self.authoring.prefab_assets.is_empty() {
                    self.authoring.prefab_choice =
                        (self.authoring.prefab_choice + 1) % self.authoring.prefab_assets.len();
                }
                Ok(())
            }
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(crate) fn field_key(
        &mut self,
        key: KeyCode,
        text: Option<&str>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.designing_ui() && self.field.is_some() {
            return self.ui_field_key(key, text);
        }
        if key == KeyCode::Escape {
            self.field = None;
            return Ok(());
        }
        if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter)
            && matches!(self.inspector, InspectorMode::Components(_))
        {
            let (_, text) = self.field.clone().ok_or("missing component field")?;
            let binding = self
                .component_edit
                .clone()
                .ok_or("missing component field binding")?;
            return self.commit_component_binding(&binding, &text);
        }
        let Some((index, value)) = &mut self.field else {
            return Ok(());
        };
        if key == KeyCode::Backspace {
            value.pop();
            return Ok(());
        }
        if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
            self.trace.pending = true;
            self.trace.last_outcome = None;
            if self.inspector == InspectorMode::Lighting {
                let (index, value) = (*index, value.clone());
                return self.edit_light_field(index, &value);
            }
            if self.inspector == InspectorMode::Audio && matches!(*index, 6 | 7) {
                let node = *self
                    .instances
                    .get(self.selected)
                    .ok_or("missing selected node")?;
                let mut source = self
                    .scene
                    .component::<voxy_gameplay::AudioSource>(node)?
                    .cloned()
                    .ok_or("selected object has no audio source")?;
                if *index == 6 {
                    source.asset.clone_from(value);
                } else {
                    source.import_settings = if value.is_empty() {
                        None
                    } else {
                        Some(value.clone())
                    };
                }
                if !source.valid() {
                    return Err("invalid audio asset ID".into());
                }
                self.scene.insert_component(node, source)?;
                self.commit_authoring()?;
                self.field = None;
                return Ok(());
            }
            if let InspectorMode::ImportSettings | InspectorMode::PartSizes(_) = self.inspector {
                let (index, text) = (*index, value.clone());
                return self.edit_resource_field(index, &text);
            }
            if self.inspector == InspectorMode::Physics {
                let node = *self
                    .instances
                    .get(self.selected)
                    .ok_or("missing selected node")?;
                let character = self.scene.component::<CharacterBody>(node)?.is_some();
                let collider = self.scene.component::<BoxCollider>(node)?.is_some();
                let trigger = self
                    .scene
                    .component::<voxy_gameplay::BoxTrigger>(node)?
                    .is_some();
                if let Some(mut body) = self
                    .scene
                    .component::<voxy_gameplay::KinematicBody>(node)?
                    .copied()
                    && let Some(axis) = crate::prefab_fields::physics_body_field(
                        character, collider, trigger, *index,
                    )
                    .filter(|axis| *axis < 3)
                {
                    let velocity = value.parse::<f64>()?;
                    if !velocity.is_finite() {
                        return Err("kinematic velocity must be finite".into());
                    }
                    body.velocity_m_s[axis] = velocity;
                    self.scene.insert_component(node, body)?;
                    self.commit_authoring()?;
                    self.field = None;
                    return Ok(());
                }
                if let Some(mut body) = self
                    .scene
                    .component::<voxy_gameplay::LiquidBody>(node)?
                    .copied()
                    && let Some(field) = crate::prefab_fields::physics_body_field(
                        character, collider, trigger, *index,
                    )
                {
                    let property = value.parse::<f64>()?;
                    if !property.is_finite() || field == 0 && property <= 0. {
                        return Err(
                            "body properties must be finite and mass must be positive".into()
                        );
                    }
                    if field == 0 {
                        if self
                            .scene
                            .component::<voxy_gameplay::LiquidMassDistribution>(node)?
                            .is_some()
                        {
                            return Err(
                                "change the explicit mass distribution together with total mass"
                                    .into(),
                            );
                        }
                        body.mass_kg = property;
                    } else {
                        body.initial_velocity_m_s[field - 1] = property;
                    }
                    self.scene.insert_component(node, body)?;
                    self.commit_authoring()?;
                    self.field = None;
                    return Ok(());
                }
                if let Some(member) = crate::prefab_fields::physics_layer_field_at(
                    character, collider, trigger, *index,
                ) {
                    let value = value
                        .parse::<u32>()
                        .map_err(|_| "collision layers require an integer from 0 to 4294967295")?;
                    let mut layers = self
                        .scene
                        .component::<voxy_gameplay::CollisionLayers>(node)?
                        .copied()
                        .unwrap_or_default();
                    if member == "membership" {
                        layers.membership = value;
                    } else {
                        layers.mask = value;
                    }
                    self.scene.insert_component(node, layers)?;
                    self.commit_authoring()?;
                    self.field = None;
                    return Ok(());
                }
            }
            let node = *self
                .instances
                .get(self.selected)
                .ok_or("missing selected node")?;
            if self.inspector == InspectorMode::Material
                && let Some(fog) = self
                    .scene
                    .component::<voxy_scene::FogVolume>(node)?
                    .copied()
                && self.scene.component::<SceneMaterial>(node)?.is_none()
            {
                let fog = crate::fog_fields::edit(fog, *index, value)?;
                fog.world_bounds(self.scene.world_matrix(node)?)?;
                self.scene.insert_component(node, fog)?;
                self.commit_authoring()?;
                self.field = None;
                return Ok(());
            }
            let value: f32 = value.parse()?;
            if !value.is_finite() {
                return Err("property must be finite".into());
            }
            if self.inspector == InspectorMode::Mixer {
                let field_index = *index;
                let field_value = value;
                self.edit_audio_mixer_field(node, field_index, field_value)?;
                self.field = None;
                return Ok(());
            }
            if self.inspector == InspectorMode::Audio {
                let mut source = self
                    .scene
                    .component::<voxy_gameplay::AudioSource>(node)?
                    .cloned()
                    .ok_or("selected object has no audio source")?;
                match *index {
                    0 => source.gain = value,
                    1 if value.fract().abs() < f32::EPSILON && (0.0..=15.0).contains(&value) => {
                        source.bus = value.to_string().parse()?;
                    }
                    2 | 3 if value == 0. || value.to_bits() == 1_f32.to_bits() => {
                        let enabled = value.to_bits() == 1_f32.to_bits();
                        if *index == 2 {
                            source.looping = enabled;
                        } else {
                            source.spatial = enabled;
                        }
                    }
                    4 => source.near = value,
                    5 => source.far = value,
                    _ => return Err("audio requires bus 0..15 and toggle 0/1".into()),
                }
                if !source.valid() {
                    return Err("invalid audio gain or attenuation range".into());
                }
                self.scene.insert_component(node, source)?;
                self.commit_authoring()?;
                self.field = None;
                return Ok(());
            }
            if self.inspector == InspectorMode::Material {
                let index = *index;
                let has_mat = self.scene.component::<SceneMaterial>(node)?.is_some()
                    || self.scene.component::<DirectionalLight>(node)?.is_none();
                if has_mat && index <= 4 {
                    let mut material = self
                        .scene
                        .component::<SceneMaterial>(node)?
                        .copied()
                        .unwrap_or_default();
                    match index {
                        0..=3 => material.tint[index] = value,
                        4 if value == 0. || value.to_bits() == 1_f32.to_bits() => {
                            material.lit = value.to_bits() == 1_f32.to_bits();
                        }
                        _ => return Err("material field requires RGBA [0,1], Lit 0/1".into()),
                    }
                    if !material.valid() {
                        return Err("opaque material requires RGB in [0,1] and alpha 1".into());
                    }
                    self.scene.insert_component(node, material)?;
                } else {
                    let light_idx = if has_mat { index - 5 } else { index };
                    let mut light = self
                        .scene
                        .component::<DirectionalLight>(node)?
                        .copied()
                        .ok_or("selected object has no directional light")?;
                    match light_idx {
                        0..=2 => light.direction[light_idx] = value,
                        3 => light.intensity = value,
                        _ => {
                            return Err(
                                "light field requires direction XYZ and intensity 0..10".into()
                            );
                        }
                    }
                    if !light.valid() {
                        return Err(
                            "directional light requires nonzero direction and intensity 0..10"
                                .into(),
                        );
                    }
                    self.scene.insert_component(node, light)?;
                }
                self.commit_authoring()?;
                self.field = None;
                return Ok(());
            }
            if self.inspector == InspectorMode::Behavior {
                let index = *index;
                let mut motion = self
                    .scene
                    .component::<voxy_gameplay::AngularMotion>(node)?
                    .copied()
                    .ok_or("selected object has no angular motion")?;
                match index {
                    0..=2 => motion.axis[index] = value,
                    3 => motion.radians_per_second = f64::from(value),
                    _ => return Err("unknown angular motion property".into()),
                }
                if !motion.valid() {
                    return Err(
                        "motion requires a nonzero finite axis and bounded finite rate".into(),
                    );
                }
                self.scene.insert_component(node, motion)?;
                self.commit_authoring()?;
                self.field = None;
                return Ok(());
            }
            if self.inspector == InspectorMode::Physics {
                let index = *index;
                let base = crate::prefab_fields::physics_base_fields(
                    self.scene.component::<CharacterBody>(node)?.is_some(),
                    self.scene.component::<BoxCollider>(node)?.is_some(),
                );
                if let Some(mut trigger) = self
                    .scene
                    .component::<voxy_gameplay::BoxTrigger>(node)?
                    .copied()
                    && let Some(axis) = index.checked_sub(base).filter(|axis| *axis < 3)
                {
                    trigger.half_extents[axis] = value;
                    self.scene.insert_component(node, trigger)?;
                    self.commit_authoring()?;
                    self.field = None;
                    return Ok(());
                }
                if let Some(mut body) = self.scene.component::<CharacterBody>(node)?.copied() {
                    match index {
                        0..=2 => body.half_extents[index] = value,
                        3 => body.speed = f64::from(value),
                        4 => body.gravity = f64::from(value),
                        5 => body.jump_speed = f64::from(value),
                        _ => return Err("unknown character property".into()),
                    }
                    self.scene.insert_component(node, body)?;
                } else if let Some(mut collider) =
                    self.scene.component::<BoxCollider>(node)?.copied()
                {
                    if index > 2 {
                        return Err("unknown collider property".into());
                    }
                    collider.half_extents[index] = value;
                    self.scene.insert_component(node, collider)?;
                } else {
                    return Err("selected object has no physics component".into());
                }
                self.commit_authoring()?;
                self.field = None;
                return Ok(());
            }
            let original = self.scene.local(node)?;
            let mut local = original;
            match *index {
                0..=2 => local.translation[*index] = value,
                3..=5 => {
                    let (x, y, z) = local.rotation.to_euler(glam::EulerRot::XYZ);
                    let mut rotation = [x, y, z];
                    rotation[*index - 3] = value.to_radians();
                    local.rotation = glam::Quat::from_euler(
                        glam::EulerRot::XYZ,
                        rotation[0],
                        rotation[1],
                        rotation[2],
                    );
                }
                6..=8 => local.scale[*index - 6] = value,
                _ => return Err("unknown transform field".into()),
            }
            self.scene.set_local(node, local)?;
            self.commit_authoring()?;
            self.field = None;
            return Ok(());
        }
        if matches!(self.inspector, InspectorMode::Components(_))
            || self.inspector == InspectorMode::Audio && matches!(*index, 6 | 7)
        {
            if let Some(text) = text
                && value.len() + text.len() <= 1024
                && !text.chars().any(char::is_control)
            {
                value.push_str(text);
            }
            return Ok(());
        }
        if let Some(text) = text
            && value.len() + text.len() <= 32
            && text.chars().all(|c| match c {
                ',' => matches!(self.inspector, InspectorMode::PartSizes(_)),
                _ => c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'),
            })
        {
            value.push_str(text);
        }
        Ok(())
    }

    pub(crate) fn expand_model(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let owner = *self
            .instances
            .get(self.selected)
            .ok_or("no selected model")?;
        if self.scene.component::<ModelPart>(owner)?.is_some() {
            return Err("model hierarchy already expanded".into());
        }
        let id = self
            .scene
            .component::<ModelInstance>(owner)?
            .ok_or("missing model")?
            .asset
            .clone();
        let asset = self.catalog.snapshot(&id).ok_or("model still loading")?;
        if asset.value().nodes.is_empty() {
            return Err("selected asset has no glTF hierarchy".into());
        }
        let mut document = self.authoring_document()?;
        if document.objects.len() + asset.value().nodes.len() > scene_limits::OBJECTS {
            return Err("scene capacity exceeded".into());
        }
        let old_id = document.objects[self.selected].id.clone();
        // Keep the selected object as a container; its part index is one past the nodes.
        document.objects[self.selected].components.insert(
            "editor.model-part.v1".into(),
            serde_json::to_value(ModelPart { node: u32::MAX })?,
        );
        let next = self
            .authoring
            .next_object_id
            .checked_add(u64::try_from(asset.value().nodes.len())?)
            .ok_or("object identity exhausted")?;
        let ids: Vec<_> = (self.authoring.next_object_id..next)
            .map(|index| ObjectId(format!("model-{index}")))
            .collect();
        for (index, node) in asset.value().nodes.iter().enumerate() {
            document.objects.push(SceneObject {
                id: ids[index].clone(),
                parent: Some(
                    node.parent
                        .map_or_else(|| old_id.clone(), |parent| ids[parent].clone()),
                ),
                name: node.name.clone(),
                active: true,
                translation: node.local.translation.to_array(),
                precise_translation_bits: None,
                rotation: node.local.rotation.to_array(),
                scale: node.local.scale.to_array(),
                components: BTreeMap::from([
                    (
                        "editor.model.v1".into(),
                        serde_json::Value::String(id.0.clone()),
                    ),
                    (
                        "editor.model-part.v1".into(),
                        serde_json::to_value(ModelPart {
                            node: u32::try_from(index)?,
                        })?,
                    ),
                ]),
            });
        }
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit(document, &self.authoring.authoring_project.registry)?;
        self.authoring.next_object_id = next;
        self.restore_authoring()?;
        Ok(())
    }
}
