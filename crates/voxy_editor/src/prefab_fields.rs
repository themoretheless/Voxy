//! Prefab field reset resolves declared collection items by ID; ordinary vectors remain atomic.
use crate::InspectorMode;
use serde_json::Value;
use voxy_scene::SceneObject;

fn remove_field_pointer(component: Option<&mut Value>, path: &str) -> bool {
    let Some(component) = component else {
        return false;
    };
    let Some((parent, key)) = path.rsplit_once('/') else {
        return false;
    };
    let key = key.replace("~1", "/").replace("~0", "~");
    let target = if parent.is_empty() {
        Some(component)
    } else {
        component.pointer_mut(parent)
    };
    match target {
        Some(Value::Object(map)) => map.remove(&key).is_some(),
        _ => false,
    }
}

#[derive(Clone, Copy)]
enum Target {
    Translation,
    Rotation,
    Scale,
    Member(&'static str, &'static str),
}

pub(crate) fn physics_layer_field(object: &SceneObject, index: usize) -> Option<&'static str> {
    physics_layer_field_at(
        object.components.contains_key("game.character.v1"),
        object.components.contains_key("game.box.v1"),
        object.components.contains_key("game.box-trigger.v1"),
        index,
    )
}

pub(crate) fn physics_base_fields(character: bool, collider: bool) -> usize {
    if character {
        6
    } else if collider {
        3
    } else {
        0
    }
}

pub(crate) fn physics_layer_field_at(
    character: bool,
    collider: bool,
    trigger: bool,
    index: usize,
) -> Option<&'static str> {
    let prefix = physics_base_fields(character, collider) + if trigger { 3 } else { 0 };
    ["membership", "mask"]
        .get(index.checked_sub(prefix)?)
        .copied()
}

pub(crate) fn physics_body_field(
    character: bool,
    collider: bool,
    trigger: bool,
    index: usize,
) -> Option<usize> {
    let prefix = physics_base_fields(character, collider) + if trigger { 3 } else { 0 };
    index.checked_sub(prefix + 2).filter(|field| *field < 4)
}

fn material_member(object: &SceneObject, index: usize) -> Option<(&'static str, &'static str)> {
    if crate::fog_fields::shown(object) {
        return crate::fog_fields::member(index);
    }
    let has_mat = object.components.contains_key("editor.material.v1");
    if has_mat && index <= 4 {
        return Some((
            "editor.material.v1",
            if index <= 3 { "tint" } else { "lit" },
        ));
    }
    let light_idx = if has_mat { index - 5 } else { index };
    if !object.components.contains_key("editor.light.v1") || light_idx > 3 {
        return None;
    }
    Some((
        "editor.light.v1",
        if light_idx <= 2 {
            "direction"
        } else {
            "intensity"
        },
    ))
}

fn mixer_member(object: &SceneObject, index: usize) -> Option<(&'static str, &'static str)> {
    let bus_fields = if object.components.contains_key("game.audio-bus.v1") {
        2
    } else {
        0
    };
    if index < bus_fields {
        return Some(("game.audio-bus.v1", ["bus", "gain"].get(index).copied()?));
    }
    let field = index - bus_fields;
    let reverb_fields = if object.components.contains_key("game.audio-reverb.v1") {
        if let Some(member) = match field {
            0..=2 => Some("room_size"),
            3 => Some("absorption"),
            4 => Some("wet"),
            5 => Some("damping"),
            6 => Some("pre_delay"),
            7 => Some("falloff"),
            _ => None,
        } {
            return Some(("game.audio-reverb.v1", member));
        }
        8
    } else {
        0
    };
    if !object.components.contains_key("game.audio-cone.v1") {
        return None;
    }
    let member = match field.checked_sub(reverb_fields)? {
        0 => "inner_cone_degrees",
        1 => "outer_cone_degrees",
        2 => "outer_gain",
        _ => return None,
    };
    Some(("game.audio-cone.v1", member))
}

fn target(mode: InspectorMode, index: usize, object: &SceneObject) -> Option<Target> {
    use Target::{Member, Rotation, Scale, Translation};
    let member = match mode {
        InspectorMode::Transform => {
            return match index {
                0..=2 => Some(Translation),
                3..=5 => Some(Rotation),
                6..=8 => Some(Scale),
                _ => None,
            };
        }
        InspectorMode::Behavior => (
            "game.angular-motion.v1",
            match index {
                0..=2 => "axis",
                3 => "radians_per_second",
                _ => return None,
            },
        ),
        InspectorMode::Material => material_member(object, index)?,
        InspectorMode::Lighting => crate::lighting_fields::member(object, index)?,
        InspectorMode::Physics => {
            if let Some(member) = physics_layer_field(object, index) {
                return Some(Member("game.collision-layers.v1", member));
            }
            let character = object.components.contains_key("game.character.v1");
            let collider = object.components.contains_key("game.box.v1");
            let base = physics_base_fields(character, collider);
            let has_trigger = object.components.contains_key("game.box-trigger.v1");
            let body_field = physics_body_field(character, collider, has_trigger, index);
            if object.components.contains_key("game.liquid-body.v1")
                && let Some(field) = body_field
            {
                let member = if field == 0 {
                    "mass_kg"
                } else {
                    "initial_velocity_m_s"
                };
                return Some(Member("game.liquid-body.v1", member));
            }
            if object.components.contains_key("game.kinematic-body.v1")
                && body_field.is_some_and(|axis| axis < 3)
            {
                return Some(Member("game.kinematic-body.v1", "velocity_m_s"));
            }
            if has_trigger && (base..base + 3).contains(&index) {
                return Some(Member("game.box-trigger.v1", "half_extents"));
            }
            if object.components.contains_key("game.character.v1") {
                (
                    "game.character.v1",
                    match index {
                        0..=2 => "half_extents",
                        3 => "speed",
                        4 => "gravity",
                        5 => "jump_speed",
                        _ => return None,
                    },
                )
            } else {
                (
                    "game.box.v1",
                    if index <= 2 {
                        "half_extents"
                    } else {
                        return None;
                    },
                )
            }
        }
        InspectorMode::Audio => (
            "game.audio-source.v1",
            *["gain", "bus", "looping", "spatial", "near", "far"].get(index)?,
        ),
        InspectorMode::Mixer => mixer_member(object, index)?,
        InspectorMode::ImportSettings
        | InspectorMode::PartSizes(_)
        | InspectorMode::Components(_)
        | InspectorMode::Collections(_, _)
        | InspectorMode::Registry(_)
        | InspectorMode::GameUi
        | InspectorMode::Profiler => return None,
    };
    Some(Member(member.0, member.1))
}

fn value(target: Target, object: &SceneObject) -> Option<Value> {
    match target {
        Target::Translation => Some(serde_json::json!(object.translation)),
        Target::Rotation => Some(serde_json::json!(object.rotation)),
        Target::Scale => Some(serde_json::json!(object.scale)),
        Target::Member(schema, member) => object.components.get(schema)?.get(member).cloned(),
    }
}

fn built_in_overridden(
    mode: InspectorMode,
    index: usize,
    object: &SceneObject,
    base: &SceneObject,
) -> bool {
    let Some(target) = target(mode, index, object) else {
        return false;
    };
    value(target, base)
        .is_some_and(|base| value(target, object).is_some_and(|current| current != base))
}

fn built_in_reset(
    mode: InspectorMode,
    index: usize,
    object: &mut SceneObject,
    base: &SceneObject,
) -> Result<(), &'static str> {
    let target = target(mode, index, object).ok_or("field has no prefab reset target")?;
    match target {
        Target::Translation => object.translation = base.translation,
        Target::Rotation => object.rotation = base.rotation,
        Target::Scale => object.scale = base.scale,
        Target::Member(schema, member) => {
            let replacement = value(target, base).ok_or("prefab has no inherited field")?;
            let field = object
                .components
                .get_mut(schema)
                .and_then(|value| value.get_mut(member))
                .ok_or("component field is unavailable")?;
            *field = replacement;
        }
    }
    Ok(())
}

impl crate::App {
    pub(super) fn prefab_field_base(
        &self,
    ) -> Result<Option<SceneObject>, Box<dyn std::error::Error>> {
        let metadata = self
            .authoring
            .history
            .as_ref()
            .ok_or("missing history")?
            .metadata();
        if metadata.is_null() {
            return Ok(None);
        }
        let snapshot: crate::prefab_authoring::AuthoredScene =
            serde_json::from_value(metadata.clone())?;
        let selected = self
            .object_ids
            .get(self.selected)
            .ok_or("missing selected object")?;
        if snapshot
            .source
            .objects
            .iter()
            .any(|object| &object.id == selected)
        {
            return Ok(None);
        }
        let baseline = snapshot.source.instance_baseline(
            &self.authoring.authoring_project.registry,
            voxy_scene::PrefabLimits {
                max_objects: 128,
                max_instances: 128,
                max_depth: 16,
            },
            |asset| {
                snapshot.dependencies.get(asset).cloned().ok_or_else(|| {
                    voxy_scene::DocumentError::Invalid(format!("missing historical prefab {asset}"))
                })
            },
        )?;
        Ok(baseline
            .objects
            .into_iter()
            .find(|object| &object.id == selected))
    }

    pub(super) fn prefab_overridden_fields(
        &self,
        document: &voxy_scene::SceneDocument,
    ) -> Result<std::collections::BTreeSet<usize>, Box<dyn std::error::Error>> {
        if self.play.playing.is_some() || document.objects.is_empty() {
            return Ok(Default::default());
        }
        let Some(base) = self.prefab_field_base()? else {
            return Ok(Default::default());
        };
        let Some(object) = document.objects.get(self.selected) else {
            return Ok(Default::default());
        };
        if matches!(self.inspector, InspectorMode::Components(_)) {
            return Ok(crate::component_fields::fields(object)?
                .into_iter()
                .enumerate()
                .filter_map(|(index, field)| {
                    let differs = field
                        .prefab_reset_value(
                            object,
                            &base,
                            &self.authoring.authoring_project.registry,
                        )
                        .ok()
                        .flatten()
                        .is_some_and(|(path, inherited)| {
                            object.components[&field.schema]
                                .pointer(&path)
                                .is_some_and(|value| value != &inherited)
                        });
                    differs.then_some(index)
                })
                .collect());
        }
        Ok((0..13)
            .filter(|&index| built_in_overridden(self.inspector, index, object, &base))
            .collect())
    }

    pub(super) fn reset_prefab_field(
        &mut self,
        index: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if self.play.playing.is_some() {
            return Err("stop playing before resetting a prefab field".into());
        }
        let mut snapshot = self.prefab_reset_snapshot()?;
        let base = self
            .prefab_field_base()?
            .ok_or("selected object is not a prefab instance")?;
        let mut document = self.authoring_document()?;
        let object = document
            .objects
            .get_mut(self.selected)
            .ok_or("missing selected object")?;
        let generic_schema = if matches!(self.inspector, InspectorMode::Components(_)) {
            crate::component_fields::fields(object)?
                .into_iter()
                .nth(index)
                .map(|field| field.schema)
        } else {
            None
        };
        if matches!(self.inspector, InspectorMode::Components(_)) {
            let field = crate::component_fields::fields(object)?
                .into_iter()
                .nth(index)
                .ok_or("missing component field")?;
            match field.prefab_reset_value(
                object,
                &base,
                &self.authoring.authoring_project.registry,
            )? {
                Some((path, replacement)) => {
                    *object
                        .components
                        .get_mut(&field.schema)
                        .and_then(|value| value.pointer_mut(&path))
                        .ok_or("component field disappeared")? = replacement;
                }
                None => {
                    // An optional field absent from the prefab inherits the
                    // codec default when its local override is removed.
                    if !remove_field_pointer(object.components.get_mut(&field.schema), &field.path)
                    {
                        return Err("prefab has no inherited field for this item".into());
                    }
                }
            }
        } else {
            built_in_reset(self.inspector, index, object, &base)?;
        }
        // An explicit field reset may split a legacy atomic component override.
        // Merely loading/saving old files continues to preserve atomic semantics.
        if let Some(Target::Member(schema, _)) = target(self.inspector, index, object) {
            for instance in &mut snapshot.source.instances {
                for (local, overrides) in &mut instance.overrides {
                    if voxy_scene::instance_object_id(&instance.id, local) == object.id {
                        overrides.components.remove(schema);
                    }
                }
            }
        }
        if let Some(schema) = generic_schema {
            for instance in &mut snapshot.source.instances {
                for (local, overrides) in &mut instance.overrides {
                    if voxy_scene::instance_object_id(&instance.id, local) == object.id {
                        overrides.components.remove(&schema);
                    }
                }
            }
        }
        self.commit_prefab_reset(snapshot, document)
    }
    pub(super) fn prefab_reset_snapshot(
        &self,
    ) -> Result<crate::prefab_authoring::AuthoredScene, Box<dyn std::error::Error>> {
        let observed = self
            .authoring
            .authoring_source
            .as_ref()
            .ok_or("missing observed prefab scene")?;
        self.authoring.authoring_project.validate(observed)?;
        let snapshot: crate::prefab_authoring::AuthoredScene = serde_json::from_value(
            self.authoring
                .history
                .as_ref()
                .ok_or("missing history")?
                .metadata()
                .clone(),
        )?;
        for (asset, expected) in &snapshot.dependencies {
            if observed.value().dependencies.get(asset) != Some(expected) {
                return Err("historical prefab source changed; reload before resetting".into());
            }
        }
        Ok(snapshot)
    }
    pub(super) fn commit_prefab_reset(
        &mut self,
        mut snapshot: crate::prefab_authoring::AuthoredScene,
        document: voxy_scene::SceneDocument,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.validate_authoring_document(&document)?;
        let registry = &self.authoring.authoring_project.registry;
        let baseline = snapshot.source.instance_baseline(
            registry,
            voxy_scene::PrefabLimits {
                max_objects: 128,
                max_instances: 128,
                max_depth: 16,
            },
            |asset| {
                snapshot.dependencies.get(asset).cloned().ok_or_else(|| {
                    voxy_scene::DocumentError::Invalid(format!("missing historical prefab {asset}"))
                })
            },
        )?;
        snapshot.source = snapshot
            .source
            .capture_edits(&baseline, &document, registry, 128)?;
        snapshot.expanded = document.clone();
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit_with_metadata(document, serde_json::to_value(snapshot)?, registry)?;
        self.restore_authoring()?;
        self.field = None;
        self.panel_cache = None;
        Ok(())
    }
}

#[cfg(test)]
mod collection_reset_tests {
    use crate::{App, InspectorMode, ModelSource, component_fields::fields, panels::Action};
    #[derive(serde::Serialize, serde::Deserialize)]
    struct List {
        items: Vec<Item>,
    }
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Item {
        id: String,
        count: u32,
        gain: u32,
    }
    fn field(app: &App, item: &str, member: &str) -> usize {
        let document = app.authoring_document().unwrap();
        let index = document.objects[0].components["custom.list"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .position(|value| value["id"] == item)
            .unwrap();
        fields(&document.objects[0])
            .unwrap()
            .iter()
            .position(|field| {
                field.schema == "custom.list" && field.path == format!("/items/{index}/{member}")
            })
            .unwrap()
    }
    fn reset_item(app: &mut App, id: &str) {
        app.inspector = InspectorMode::Collections(0, 0);
        let document = app.authoring_document().unwrap();
        let lists = crate::component_collections::collections(
            &document.objects[0],
            &app.authoring.authoring_project.registry,
        )
        .unwrap();
        let key = lists
            .iter()
            .find(|list| list.schema == "custom.list")
            .unwrap()
            .key;
        let action = Action::CollectionReset(key, crate::component_collections::item_key(id));
        let mut panels =
            crate::panels::Panels::with_registry(app.authoring.authoring_project.registry.clone())
                .unwrap();
        panels.collection_resets = app.prefab_collection_resets(&document).unwrap();
        panels
            .build(
                &document,
                app.selected,
                glam::Vec2::new(1000.0, 700.0),
                false,
                None,
                0,
                false,
                app.inspector,
                "",
                "",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        let rect = panels
            .regions
            .iter()
            .find(|(_, target)| *target == action)
            .unwrap()
            .0;
        let point = glam::Vec2::new(rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        assert_eq!(panels.hit(point), Some(action));
        app.panels = Some(panels);
        assert_eq!(app.panel_target(point).unwrap(), Some(action));
        app.panel_action(action).unwrap();
    }
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn collection_member_reset_preserves_topology_other_members_and_source_inheritance() {
        let root = std::env::temp_dir().join(format!("voxy-item-reset-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let model = root.join("mesh.obj");
        std::fs::write(&model, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mut registry = crate::editor_component_registry().unwrap();
        registry.register::<List>("custom.list").unwrap();
        registry
            .declare_identified_collection("custom.list", "/items", "id")
            .unwrap();
        let mut app =
            crate::configured_app_with_registry(&ModelSource::File(model), None, false, registry)
                .unwrap();
        let mut leaf = app.authoring_document().unwrap();
        leaf.objects[0].components.insert("custom.list".into(), serde_json::json!({"items":[
            {"id":"a","count":1,"gain":10},{"id":"b","count":2,"gain":20},{"id":"c","count":3,"gain":30}]}));
        let prefab = root.join("leaf.prefab");
        std::fs::write(&prefab, leaf.to_json().unwrap()).unwrap();
        let scene = root.join("scene.json");
        std::fs::write(
            &scene,
            serde_json::json!({"version":1,"objects":[],"instances":[
            {"id":"outer","asset":"leaf.prefab","parent":null,"overrides":{}}]})
            .to_string(),
        )
        .unwrap();
        app.configure_scene(&scene).unwrap();
        let mut edited = app.authoring_document().unwrap();
        edited.objects[0].components.get_mut("custom.list").unwrap()["items"] = serde_json::json!([
            {"id":"b","count":9,"gain":20},{"id":"local","count":7,"gain":7},{"id":"a","count":8,"gain":11}]);
        app.authoring
            .history
            .as_mut()
            .unwrap()
            .commit(edited.clone(), &app.authoring.authoring_project.registry)
            .unwrap();
        app.restore_authoring().unwrap();
        app.save_authoring().unwrap();
        app.inspector = InspectorMode::Components(0);
        let b_count = field(&app, "b", "count");
        let marks = app.prefab_overridden_fields(&edited).unwrap();
        assert!(marks.contains(&b_count));
        assert!(!marks.contains(&field(&app, "b", "gain")));
        assert!(!marks.contains(&field(&app, "b", "id")));
        assert!(!marks.contains(&field(&app, "local", "count")));
        let old_metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        app.panel_action(Action::ResetField(b_count)).unwrap();
        let reset = app.authoring_document().unwrap();
        let mut expected = edited.clone();
        expected.objects[0]
            .components
            .get_mut("custom.list")
            .unwrap()["items"][0]["count"] = serde_json::json!(2);
        assert_eq!(reset, expected);
        assert!(
            !app.prefab_overridden_fields(&reset)
                .unwrap()
                .contains(&b_count)
        );
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), edited);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &old_metadata
        );
        app.edit_key(winit::keyboard::KeyCode::KeyY).unwrap();
        assert_eq!(app.authoring_document().unwrap(), reset);
        let metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        assert!(
            app.panel_action(Action::ResetField(field(&app, "local", "count")))
                .is_err()
        );
        assert!(
            app.panel_action(Action::ResetField(field(&app, "b", "id")))
                .is_err()
        );
        assert_eq!(app.authoring_document().unwrap(), reset);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &metadata
        );
        app.save_authoring().unwrap();
        let saved: voxy_scene::PrefabSceneDocument =
            serde_json::from_slice(&std::fs::read(&scene).unwrap()).unwrap();
        let changes = &saved.instances[0].overrides[&leaf.objects[0].id].component_collections["custom.list"]
            ["/items"];
        assert!(!changes.members.contains_key("b"));
        assert!(changes.removed.contains("c"));
        assert!(changes.added.contains_key("local"));
        assert_eq!(changes.members["a"]["/gain"], 11);
        leaf.objects[0].components.get_mut("custom.list").unwrap()["items"] = serde_json::json!([
            {"id":"c","count":3,"gain":30},{"id":"a","count":100,"gain":10},{"id":"b","count":4,"gain":40}]);
        std::fs::write(&prefab, leaf.to_json().unwrap()).unwrap();
        app.load_authoring().unwrap();
        let inherited = app.authoring_document().unwrap();
        assert_eq!(
            inherited.objects[0].components["custom.list"]["items"],
            serde_json::json!([
            {"id":"b","count":4,"gain":40},{"id":"local","count":7,"gain":7},{"id":"a","count":8,"gain":11}])
        );
        app.panel_action(Action::ResetField(field(&app, "a", "count")))
            .unwrap();
        assert_eq!(
            app.authoring_document().unwrap().objects[0].components["custom.list"]["items"][2]["count"],
            100
        );
        app.save_authoring().unwrap();
        app.load_authoring().unwrap();
        assert_eq!(
            app.authoring_document().unwrap().objects[0].components["custom.list"]["items"][2]["gain"],
            11
        );
        let before_whole = app.authoring_document().unwrap();
        let before_whole_metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        reset_item(&mut app, "a");
        let whole_reset = app.authoring_document().unwrap();
        assert_eq!(
            whole_reset.objects[0].components["custom.list"]["items"],
            serde_json::json!([
            {"id":"b","count":4,"gain":40},{"id":"local","count":7,"gain":7},{"id":"a","count":100,"gain":10}])
        );
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), before_whole);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &before_whole_metadata
        );
        app.edit_key(winit::keyboard::KeyCode::KeyY).unwrap();
        assert_eq!(app.authoring_document().unwrap(), whole_reset);
        reset_item(&mut app, "local");
        let local_reset = app.authoring_document().unwrap();
        assert_eq!(
            local_reset.objects[0].components["custom.list"]["items"],
            serde_json::json!([
            {"id":"b","count":4,"gain":40},{"id":"a","count":100,"gain":10}])
        );
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), whole_reset);
        app.edit_key(winit::keyboard::KeyCode::KeyY).unwrap();
        assert_eq!(app.authoring_document().unwrap(), local_reset);
        app.save_authoring().unwrap();
        app.load_authoring().unwrap();
        assert_eq!(app.authoring_document().unwrap(), local_reset);
        let saved: voxy_scene::PrefabSceneDocument =
            serde_json::from_slice(&std::fs::read(&scene).unwrap()).unwrap();
        let changes = &saved.instances[0].overrides[&leaf.objects[0].id].component_collections["custom.list"]
            ["/items"];
        assert!(changes.added.is_empty());
        assert!(changes.members.is_empty());
        assert!(changes.removed.contains("c"));
        assert!(changes.order.is_some());
        let key = crate::component_collections::collections(
            &local_reset.objects[0],
            &app.authoring.authoring_project.registry,
        )
        .unwrap()[0]
            .key;
        assert!(
            app.prefab_collection_order_resets(&local_reset)
                .unwrap()
                .contains(&key)
        );
        let before_order_metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        app.inspector = InspectorMode::Collections(0, 0);
        let mut panels =
            crate::panels::Panels::with_registry(app.authoring.authoring_project.registry.clone())
                .unwrap();
        panels.collection_order_resets = app.prefab_collection_order_resets(&local_reset).unwrap();
        panels.collection_deleted_resets =
            app.prefab_collection_deleted_resets(&local_reset).unwrap();
        panels
            .build(
                &local_reset,
                app.selected,
                glam::Vec2::new(1000.0, 700.0),
                false,
                None,
                0,
                false,
                app.inspector,
                "",
                "",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        let action = Action::CollectionResetOrder(key);
        let restore_rect = panels
            .regions
            .iter()
            .find(|(_, action)| *action == Action::CollectionRestoreDeleted(key))
            .unwrap()
            .0;
        assert_eq!(
            panels.hit(glam::Vec2::new(
                restore_rect[0] + restore_rect[2] / 2.0,
                restore_rect[1] + restore_rect[3] / 2.0
            )),
            Some(Action::CollectionRestoreDeleted(key))
        );
        let rect = panels
            .regions
            .iter()
            .find(|(_, target)| *target == action)
            .unwrap()
            .0;
        let point = glam::Vec2::new(rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        assert_eq!(panels.hit(point), Some(action));
        app.panels = Some(panels);
        assert_eq!(app.panel_target(point).unwrap(), Some(action));
        app.panel_action(action).unwrap();
        let ordered = app.authoring_document().unwrap();
        assert_eq!(
            ordered.objects[0].components["custom.list"]["items"],
            serde_json::json!([
                {"id":"a","count":100,"gain":10}, {"id":"b","count":4,"gain":40}
            ])
        );
        assert!(
            app.prefab_collection_order_resets(&ordered)
                .unwrap()
                .is_empty()
        );
        let snapshot: crate::prefab_authoring::AuthoredScene =
            serde_json::from_value(app.authoring.history.as_ref().unwrap().metadata().clone())
                .unwrap();
        let changes = &snapshot.source.instances[0].overrides[&leaf.objects[0].id]
            .component_collections["custom.list"]["/items"];
        assert!(changes.order.is_none());
        assert!(changes.removed.contains("c"));
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), local_reset);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &before_order_metadata
        );
        app.edit_key(winit::keyboard::KeyCode::KeyY).unwrap();
        assert_eq!(app.authoring_document().unwrap(), ordered);
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert!(
            app.prefab_collection_deleted_resets(&local_reset)
                .unwrap()
                .contains(&key)
        );
        let before_restore_metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        app.panel_action(Action::CollectionRestoreDeleted(key))
            .unwrap();
        let restored = app.authoring_document().unwrap();
        assert_eq!(
            restored.objects[0].components["custom.list"]["items"],
            serde_json::json!([
                {"id":"b","count":4,"gain":40}, {"id":"c","count":3,"gain":30}, {"id":"a","count":100,"gain":10}
            ])
        );
        assert!(
            app.prefab_collection_deleted_resets(&restored)
                .unwrap()
                .is_empty()
        );
        let snapshot: crate::prefab_authoring::AuthoredScene =
            serde_json::from_value(app.authoring.history.as_ref().unwrap().metadata().clone())
                .unwrap();
        let changes = &snapshot.source.instances[0].overrides[&leaf.objects[0].id]
            .component_collections["custom.list"]["/items"];
        assert!(changes.removed.is_empty());
        assert!(changes.order.is_some());
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), local_reset);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &before_restore_metadata
        );
        app.edit_key(winit::keyboard::KeyCode::KeyY).unwrap();
        assert_eq!(app.authoring_document().unwrap(), restored);
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        // Changed external sources reject Reset before publishing any history.
        app.panel_action(Action::CollectionDelete(
            key,
            crate::component_collections::item_key("b"),
        ))
        .unwrap();
        let two_deleted = app.authoring_document().unwrap();
        let two_deleted_metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        let mut panels =
            crate::panels::Panels::with_registry(app.authoring.authoring_project.registry.clone())
                .unwrap();
        panels.collection_deleted_items =
            app.prefab_collection_deleted_items(&two_deleted).unwrap();
        assert_eq!(panels.collection_deleted_items[&key].len(), 2);
        // Exercise the chooser's second page independently of prefab mutation.
        let third = crate::component_collections::item_key("third");
        let fourth = crate::component_collections::item_key("fourth");
        panels
            .collection_deleted_items
            .get_mut(&key)
            .unwrap()
            .extend([(third, "Third".into()), (fourth, "Fourth".into())]);
        panels.deleted_page = 1;
        panels
            .build(
                &two_deleted,
                app.selected,
                glam::Vec2::new(1000.0, 700.0),
                false,
                None,
                0,
                false,
                app.inspector,
                "",
                "",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        let fourth_action = Action::CollectionRestoreItem(key, fourth);
        let fourth_rect = panels
            .regions
            .iter()
            .find(|(_, target)| *target == fourth_action)
            .unwrap()
            .0;
        assert_eq!(
            panels.hit(glam::Vec2::new(
                fourth_rect[0] + fourth_rect[2] / 2.0,
                fourth_rect[1] + fourth_rect[3] / 2.0
            )),
            Some(fourth_action)
        );
        assert!(
            !panels
                .regions
                .iter()
                .any(|(_, target)| *target == Action::CollectionRestoreItem(key, third))
        );
        panels
            .collection_deleted_items
            .get_mut(&key)
            .unwrap()
            .truncate(2);
        panels.deleted_page = 0;
        panels
            .build(
                &two_deleted,
                app.selected,
                glam::Vec2::new(1000.0, 700.0),
                false,
                None,
                0,
                false,
                app.inspector,
                "",
                "",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        let action =
            Action::CollectionRestoreItem(key, crate::component_collections::item_key("b"));
        let rect = panels
            .regions
            .iter()
            .find(|(_, target)| *target == action)
            .unwrap()
            .0;
        let point = glam::Vec2::new(rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        assert_eq!(panels.hit(point), Some(action));
        app.panels = Some(panels);
        assert_eq!(app.panel_target(point).unwrap(), Some(action));
        app.panel_action(action).unwrap();
        let one_restored = app.authoring_document().unwrap();
        assert_eq!(
            one_restored.objects[0].components["custom.list"]["items"],
            serde_json::json!([
                {"id":"a","count":100,"gain":10}, {"id":"b","count":4,"gain":40}
            ])
        );
        let snapshot: crate::prefab_authoring::AuthoredScene =
            serde_json::from_value(app.authoring.history.as_ref().unwrap().metadata().clone())
                .unwrap();
        let changes = &snapshot.source.instances[0].overrides[&leaf.objects[0].id]
            .component_collections["custom.list"]["/items"];
        assert_eq!(
            changes.removed,
            std::collections::BTreeSet::from(["c".to_owned()])
        );
        let stable_metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        assert!(
            app.panel_action(Action::CollectionRestoreItem(
                key,
                crate::component_collections::item_key("b")
            ))
            .is_err()
        );
        assert!(
            app.panel_action(Action::CollectionRestoreItem(
                key,
                crate::component_collections::item_key("missing")
            ))
            .is_err()
        );
        assert_eq!(app.authoring_document().unwrap(), one_restored);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &stable_metadata
        );
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), two_deleted);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &two_deleted_metadata
        );
        app.edit_key(winit::keyboard::KeyCode::KeyY).unwrap();
        assert_eq!(app.authoring_document().unwrap(), one_restored);
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert_eq!(app.authoring_document().unwrap(), local_reset);
        leaf.objects[0].components.get_mut("custom.list").unwrap()["items"][1]["gain"] =
            serde_json::json!(200);
        std::fs::write(&prefab, leaf.to_json().unwrap()).unwrap();
        let metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        let key = crate::component_collections::collections(
            &local_reset.objects[0],
            &app.authoring.authoring_project.registry,
        )
        .unwrap()[0]
            .key;
        assert!(
            app.panel_action(Action::CollectionReset(
                key,
                crate::component_collections::item_key("a")
            ))
            .is_err()
        );
        assert_eq!(app.authoring_document().unwrap(), local_reset);
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &metadata
        );
        let removed_source = leaf.objects[0].components.get_mut("custom.list").unwrap()["items"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        assert_eq!(removed_source["id"], "c");
        std::fs::write(&prefab, leaf.to_json().unwrap()).unwrap();
        app.load_authoring().unwrap();
        let absent_document = app.authoring_document().unwrap();
        let absent_metadata = app.authoring.history.as_ref().unwrap().metadata().clone();
        assert!(
            app.prefab_collection_deleted_resets(&absent_document)
                .unwrap()
                .contains(&key)
        );
        app.panel_action(Action::CollectionRestoreItem(
            key,
            crate::component_collections::item_key("c"),
        ))
        .unwrap();
        assert_eq!(app.authoring_document().unwrap(), absent_document);
        assert!(
            app.prefab_collection_deleted_resets(&absent_document)
                .unwrap()
                .is_empty()
        );
        app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
        assert_eq!(
            app.authoring.history.as_ref().unwrap().metadata(),
            &absent_metadata
        );
        app.edit_key(winit::keyboard::KeyCode::KeyY).unwrap();
        app.save_authoring().unwrap();
        app.load_authoring().unwrap();
        assert!(
            app.prefab_collection_deleted_resets(&app.authoring_document().unwrap())
                .unwrap()
                .is_empty()
        );
        leaf.objects[0].components.get_mut("custom.list").unwrap()["items"]
            .as_array_mut()
            .unwrap()
            .insert(0, removed_source);
        std::fs::write(&prefab, leaf.to_json().unwrap()).unwrap();
        app.load_authoring().unwrap();
        assert!(
            app.authoring_document().unwrap().objects[0].components["custom.list"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == "c")
        );
        app.stop_workers().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod mixer_prefab_tests {
    use crate::{App, InspectorMode, panels::Action};
    use serde_json::{Value, json};
    use std::collections::BTreeSet;
    use winit::keyboard::KeyCode;

    fn unique_root(tag: &str) -> std::path::PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "voxy-mixer-prefab-{tag}-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }
    fn reverb_value() -> Value {
        json!({"room_size": [8.0, 3.0, 10.0], "absorption": 0.3, "wet": 0.25, "damping": 0.25, "pre_delay": 0.02, "falloff": 2.0})
    }
    fn prefab_app(
        tag: &str,
        components: &[(&str, Value)],
    ) -> (App, std::path::PathBuf, std::path::PathBuf) {
        let root = unique_root(tag);
        let model = root.join("mesh.obj");
        std::fs::write(&model, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mut app = App::new(&model, false).unwrap();
        let mut leaf = app.authoring_document().unwrap();
        for (schema, value) in components {
            leaf.objects[0]
                .components
                .insert((*schema).into(), value.clone());
        }
        std::fs::write(root.join("leaf.prefab"), leaf.to_json().unwrap()).unwrap();
        let scene_path = root.join("scene.json");
        std::fs::write(
            &scene_path,
            json!({"version":1,"objects":[],"instances":[
                {"id":"outer","asset":"leaf.prefab","parent":null,"overrides":{}}
            ]})
            .to_string(),
        )
        .unwrap();
        app.configure_scene(&scene_path).unwrap();
        app.inspector = InspectorMode::Mixer;
        (app, root, scene_path)
    }
    fn document(app: &App) -> voxy_scene::SceneDocument {
        app.authoring_document().unwrap()
    }
    fn overridden(app: &App) -> BTreeSet<usize> {
        app.prefab_overridden_fields(&document(app)).unwrap()
    }
    fn edit_mixer_field(app: &mut App, index: usize, text: &str) {
        app.panel_action(Action::Field(index)).unwrap();
        app.field_key(KeyCode::Digit1, Some(text)).unwrap();
        app.field_key(KeyCode::Enter, None).unwrap();
    }
    fn reset_field(app: &mut App, index: usize) {
        app.panel_action(Action::ResetField(index)).unwrap();
    }
    fn reset_region_present(app: &mut App, index: usize) -> bool {
        let document = document(app);
        let mut panels = crate::panels::Panels::new().unwrap();
        panels.overridden_fields = app.prefab_overridden_fields(&document).unwrap();
        panels
            .build(
                &document,
                app.selected,
                glam::Vec2::new(1000.0, 700.0),
                false,
                None,
                0,
                false,
                app.inspector,
                "",
                "",
                None,
            )
            .unwrap();
        panels.frame_outcome(voxy_render::RenderOutcome::Presented);
        panels
            .regions
            .iter()
            .any(|(_, action)| *action == Action::ResetField(index))
    }
    fn finish(mut app: App, root: std::path::PathBuf) {
        app.stop_workers().unwrap();
        drop(app);
        std::fs::remove_dir_all(root).unwrap();
    }
    fn reverb(app: &App) -> voxy_gameplay::AudioReverb {
        serde_json::from_value(document(app).objects[0].components["game.audio-reverb.v1"].clone())
            .unwrap()
    }
    fn cone(app: &App) -> voxy_gameplay::AudioCone {
        serde_json::from_value(document(app).objects[0].components["game.audio-cone.v1"].clone())
            .unwrap()
    }

    #[test]
    fn mixer_bus_and_reverb_rows_mark_overrides_and_reset() {
        let (mut app, root, _) = prefab_app(
            "bus-reverb",
            &[
                ("game.audio-bus.v1", json!({"bus": 0, "gain": 0.5})),
                ("game.audio-reverb.v1", reverb_value()),
            ],
        );
        assert!(overridden(&app).is_empty());
        // Rows: 0 bus, 1 gain, 2..=4 Room X/Y/Z, 5 Absorption, 6 Wet,
        // 7 Damping, 8 Pre-delay, 9 Falloff.
        edit_mixer_field(&mut app, 6, "0.75");
        assert_eq!(overridden(&app), BTreeSet::from([6]));
        assert!(reset_region_present(&mut app, 6));
        assert!(!reset_region_present(&mut app, 5));
        edit_mixer_field(&mut app, 5, "0.5");
        assert_eq!(overridden(&app), BTreeSet::from([5, 6]));
        edit_mixer_field(&mut app, 3, "4");
        assert_eq!(overridden(&app), BTreeSet::from([2, 3, 4, 5, 6]));
        edit_mixer_field(&mut app, 1, "0.8");
        assert_eq!(overridden(&app), BTreeSet::from([1, 2, 3, 4, 5, 6]));
        edit_mixer_field(&mut app, 7, "0.75");
        assert_eq!(overridden(&app), BTreeSet::from([1, 2, 3, 4, 5, 6, 7]));
        assert!(reset_region_present(&mut app, 7));
        edit_mixer_field(&mut app, 8, "0.05");
        assert_eq!(overridden(&app), BTreeSet::from([1, 2, 3, 4, 5, 6, 7, 8]));
        edit_mixer_field(&mut app, 9, "4");
        assert_eq!(
            overridden(&app),
            BTreeSet::from([1, 2, 3, 4, 5, 6, 7, 8, 9])
        );
        reset_field(&mut app, 6);
        assert_eq!(overridden(&app), BTreeSet::from([1, 2, 3, 4, 5, 7, 8, 9]));
        assert!(!reset_region_present(&mut app, 6));
        assert_eq!(reverb(&app).wet, 0.25);
        reset_field(&mut app, 2);
        assert_eq!(overridden(&app), BTreeSet::from([1, 5, 7, 8, 9]));
        let value = reverb(&app);
        assert_eq!(value.room_size, [8.0, 3.0, 10.0]);
        assert_eq!(value.absorption, 0.5);
        assert_eq!(value.wet, 0.25);
        assert_eq!(value.damping, 0.75);
        assert_eq!(value.pre_delay, 0.05);
        assert_eq!(value.falloff, 4.0);
        edit_mixer_field(&mut app, 4, "6");
        assert_eq!(overridden(&app), BTreeSet::from([1, 2, 3, 4, 5, 7, 8, 9]));
        reset_field(&mut app, 4);
        assert_eq!(overridden(&app), BTreeSet::from([1, 5, 7, 8, 9]));
        assert_eq!(reverb(&app).room_size, [8.0, 3.0, 10.0]);
        reset_field(&mut app, 5);
        assert_eq!(overridden(&app), BTreeSet::from([1, 7, 8, 9]));
        reset_field(&mut app, 7);
        assert_eq!(overridden(&app), BTreeSet::from([1, 8, 9]));
        assert!(!reset_region_present(&mut app, 7));
        reset_field(&mut app, 8);
        assert_eq!(overridden(&app), BTreeSet::from([1, 9]));
        assert!(!reset_region_present(&mut app, 8));
        reset_field(&mut app, 9);
        assert_eq!(overridden(&app), BTreeSet::from([1]));
        assert!(!reset_region_present(&mut app, 9));
        assert_eq!(reverb(&app), voxy_gameplay::AudioReverb::default());
        reset_field(&mut app, 1);
        assert!(overridden(&app).is_empty());
        let bus: voxy_gameplay::AudioBus = serde_json::from_value(
            document(&app).objects[0].components["game.audio-bus.v1"].clone(),
        )
        .unwrap();
        assert_eq!(bus, voxy_gameplay::AudioBus { bus: 0, gain: 0.5 });
        finish(app, root);
    }

    #[test]
    fn mixer_reverb_only_rows_persist_member_overrides_and_generic_reset() {
        let (mut app, root, scene_path) =
            prefab_app("reverb", &[("game.audio-reverb.v1", reverb_value())]);
        assert!(overridden(&app).is_empty());
        // Rows: 0..=2 Room X/Y/Z, 3 Absorption, 4 Wet, 5 Damping,
        // 6 Pre-delay, 7 Falloff.
        edit_mixer_field(&mut app, 4, "0.75");
        assert_eq!(overridden(&app), BTreeSet::from([4]));
        assert!(reset_region_present(&mut app, 4));
        edit_mixer_field(&mut app, 0, "4");
        assert_eq!(overridden(&app), BTreeSet::from([0, 1, 2, 4]));
        edit_mixer_field(&mut app, 5, "0.5");
        assert_eq!(overridden(&app), BTreeSet::from([0, 1, 2, 4, 5]));
        edit_mixer_field(&mut app, 6, "0.05");
        assert_eq!(overridden(&app), BTreeSet::from([0, 1, 2, 4, 5, 6]));
        edit_mixer_field(&mut app, 7, "4");
        assert_eq!(overridden(&app), BTreeSet::from([0, 1, 2, 4, 5, 6, 7]));
        app.save_authoring().unwrap();
        let saved: voxy_scene::PrefabSceneDocument =
            serde_json::from_slice(&std::fs::read(&scene_path).unwrap()).unwrap();
        let overrides = saved.instances[0].overrides.values().next().unwrap();
        assert!(overrides.components.is_empty());
        let members = &overrides.component_members["game.audio-reverb.v1"];
        assert_eq!(
            members.keys().map(String::as_str).collect::<Vec<_>>(),
            vec!["/damping", "/falloff", "/pre_delay", "/room_size", "/wet"]
        );
        assert_eq!(members["/room_size"], json!([4.0, 3.0, 10.0]));
        assert_eq!(members["/wet"], 0.75);
        assert_eq!(members["/damping"], 0.5);
        assert!((members["/pre_delay"].as_f64().unwrap() - 0.05).abs() < 1e-6);
        assert_eq!(members["/falloff"], 4.0);
        // Source edits inherit for non-overridden absorption while edits persist.
        let leaf_path = root.join("leaf.prefab");
        let mut leaf: voxy_scene::SceneDocument =
            serde_json::from_slice(&std::fs::read(&leaf_path).unwrap()).unwrap();
        leaf.objects[0]
            .components
            .get_mut("game.audio-reverb.v1")
            .unwrap()["absorption"] = json!(0.8);
        std::fs::write(&leaf_path, leaf.to_json().unwrap()).unwrap();
        app.load_authoring().unwrap();
        app.inspector = InspectorMode::Mixer;
        assert_eq!(
            reverb(&app),
            voxy_gameplay::AudioReverb {
                preset: None,
                room_size: [4.0, 3.0, 10.0],
                absorption: 0.8,
                wet: 0.75,
                damping: 0.5,
                pre_delay: 0.05,
                falloff: 4.0,
            }
        );
        assert_eq!(overridden(&app), BTreeSet::from([0, 1, 2, 4, 5, 6, 7]));
        // Generic Components inspector retains ordinary atomic-vector semantics.
        app.inspector = InspectorMode::Components(0);
        let fields = crate::component_fields::fields(&document(&app).objects[0]).unwrap();
        let member = |path: &str| {
            fields
                .iter()
                .position(|field| field.schema == "game.audio-reverb.v1" && field.path == path)
                .unwrap()
        };
        let absorption = member("/absorption");
        let room_x = member("/room_size/0");
        let wet = member("/wet");
        let damping = member("/damping");
        let pre_delay = member("/pre_delay");
        let falloff = member("/falloff");
        app.edit_component_field(absorption, "0.5").unwrap();
        assert!(overridden(&app).contains(&absorption));
        app.panel_action(Action::ResetField(absorption)).unwrap();
        let reset = reverb(&app);
        assert_eq!(reset.absorption, 0.8);
        assert_eq!(reset.room_size, [4.0, 3.0, 10.0]);
        assert_eq!(reset.wet, 0.75);
        assert_eq!(reset.damping, 0.5);
        assert_eq!(reset.pre_delay, 0.05);
        assert_eq!(reset.falloff, 4.0);
        let marks = overridden(&app);
        assert!(!marks.contains(&absorption));
        assert!(marks.contains(&room_x));
        assert!(marks.contains(&wet));
        assert!(marks.contains(&damping));
        assert!(marks.contains(&pre_delay));
        assert!(marks.contains(&falloff));
        finish(app, root);
    }

    #[test]
    fn mixer_bus_only_mapping_and_reset_are_unchanged() {
        let (mut app, root, _) = prefab_app(
            "bus",
            &[("game.audio-bus.v1", json!({"bus": 0, "gain": 0.5}))],
        );
        assert!(overridden(&app).is_empty());
        edit_mixer_field(&mut app, 0, "1");
        edit_mixer_field(&mut app, 1, "0.8");
        assert_eq!(overridden(&app), BTreeSet::from([0, 1]));
        reset_field(&mut app, 0);
        assert_eq!(overridden(&app), BTreeSet::from([1]));
        reset_field(&mut app, 1);
        assert!(overridden(&app).is_empty());
        let before = document(&app);
        assert!(app.panel_action(Action::ResetField(2)).is_err());
        assert_eq!(document(&app), before);
        finish(app, root);
    }

    #[test]
    fn mixer_cone_rows_mark_overrides_and_reset_with_and_without_audio_fields() {
        // Cone-only owner: rows 0 Inner, 1 Outer, 2 Outer gain.
        let (mut app, root, _) = prefab_app(
            "cone",
            &[(
                "game.audio-cone.v1",
                json!({"inner_cone_degrees": 90.0, "outer_cone_degrees": 180.0, "outer_gain": 0.5}),
            )],
        );
        assert!(overridden(&app).is_empty());
        edit_mixer_field(&mut app, 0, "30");
        edit_mixer_field(&mut app, 1, "120");
        edit_mixer_field(&mut app, 2, "0.25");
        assert_eq!(overridden(&app), BTreeSet::from([0, 1, 2]));
        assert!(reset_region_present(&mut app, 0));
        reset_field(&mut app, 0);
        assert_eq!(overridden(&app), BTreeSet::from([1, 2]));
        let value = cone(&app);
        assert_eq!(value.inner_cone_degrees, 90.0);
        assert_eq!(value.outer_cone_degrees, 120.0);
        assert_eq!(value.outer_gain, 0.25);
        reset_field(&mut app, 1);
        reset_field(&mut app, 2);
        assert!(overridden(&app).is_empty());
        assert_eq!(cone(&app), voxy_gameplay::AudioCone::default());
        finish(app, root);

        // Bus + reverb + cone: rows 0/1 bus, 2..=9 reverb, 10/11/12 cone.
        let (mut app, root, _) = prefab_app(
            "all-audio",
            &[
                ("game.audio-bus.v1", json!({"bus": 0, "gain": 0.5})),
                ("game.audio-reverb.v1", reverb_value()),
                (
                    "game.audio-cone.v1",
                    json!({"inner_cone_degrees": 90.0, "outer_cone_degrees": 180.0, "outer_gain": 0.5}),
                ),
            ],
        );
        assert!(overridden(&app).is_empty());
        edit_mixer_field(&mut app, 12, "0.25");
        assert_eq!(overridden(&app), BTreeSet::from([12]));
        edit_mixer_field(&mut app, 10, "30");
        assert_eq!(overridden(&app), BTreeSet::from([10, 12]));
        edit_mixer_field(&mut app, 7, "0.75");
        assert_eq!(overridden(&app), BTreeSet::from([7, 10, 12]));
        edit_mixer_field(&mut app, 8, "0.05");
        assert_eq!(overridden(&app), BTreeSet::from([7, 8, 10, 12]));
        edit_mixer_field(&mut app, 9, "4");
        assert_eq!(overridden(&app), BTreeSet::from([7, 8, 9, 10, 12]));
        edit_mixer_field(&mut app, 6, "0.75");
        assert_eq!(overridden(&app), BTreeSet::from([6, 7, 8, 9, 10, 12]));
        assert!(reset_region_present(&mut app, 12));
        assert!(reset_region_present(&mut app, 10));
        assert!(!reset_region_present(&mut app, 11));
        reset_field(&mut app, 12);
        reset_field(&mut app, 10);
        reset_field(&mut app, 9);
        reset_field(&mut app, 8);
        reset_field(&mut app, 7);
        reset_field(&mut app, 6);
        assert!(overridden(&app).is_empty());
        finish(app, root);
    }

    #[test]
    fn decal_texture_override_resets_to_prefab_texture() {
        let (mut app, root, _) = prefab_app(
            "decal-texture",
            &[(
                "game.decal-3d.v1",
                json!({
                    "size": [1.0, 1.0],
                    "color": [1.0, 1.0, 1.0, 1.0],
                    "lifetime": 5.0,
                    "fade": true,
                    "texture": "textures/base.png"
                }),
            )],
        );
        app.inspector = InspectorMode::Components(0);
        let document = app.authoring_document().unwrap();
        let fields = crate::component_fields::fields(&document.objects[0]).unwrap();
        let texture_index = fields
            .iter()
            .position(|field| field.schema == "game.decal-3d.v1" && field.path == "/texture")
            .unwrap();
        app.edit_component_field(texture_index, "textures/override.png")
            .unwrap();
        let edited = app.authoring_document().unwrap();
        assert_eq!(
            edited.objects[0].components["game.decal-3d.v1"]["texture"],
            "textures/override.png"
        );
        app.panel_action(Action::ResetField(texture_index)).unwrap();
        let reset = app.authoring_document().unwrap();
        assert_eq!(
            reset.objects[0].components["game.decal-3d.v1"]["texture"],
            "textures/base.png"
        );
        assert!(app.prefab_overridden_fields(&reset).unwrap().is_empty());
        finish(app, root);
    }
}
