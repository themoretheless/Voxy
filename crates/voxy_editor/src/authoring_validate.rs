//! Headless authoring validation shared by MCP tools and project validation.
//!
//! Mirrors the editor/export contract in `app::authoring` without constructing
//! an `App`, GPU or model catalog. Catalog-dependent model content checks
//! (clips, bones, imported parts, morph frames) remain in the editor/export
//! path; this module covers every headless descriptor, host binding and
//! structural rule.
use crate::{
    DirectionalLight, EditorCamera, ModelAnimation, ModelFootPlacement, ModelLocomotion,
    ModelRetarget, SceneMaterial,
};
use voxy_assets::{AssetId, AssetLocations};
use voxy_gameplay::{BoxCollider, CharacterBody, CharacterPhysics, PhysicsError};
use voxy_model_runtime::locomotion;
use voxy_scene::{
    ComponentRegistry, LoadedScene, NodeId, PrefabSceneDocument, SceneDocument, SceneGraph,
    SceneObject,
};

/// Authoring capacity shared with editor authoring and export admission.
pub(crate) const AUTHORING_CAPACITY: usize = 128;

/// Categorized project validation issues; each maps to an existing or additive
/// `project_validate` report field.
#[derive(Debug, Default)]
pub(crate) struct AuthoringReport {
    pub(crate) gameplay: Option<String>,
    pub(crate) light: Option<String>,
    pub(crate) authoring: Option<String>,
}

impl AuthoringReport {
    pub(crate) fn valid(&self) -> bool {
        self.gameplay.is_none() && self.light.is_none() && self.authoring.is_none()
    }
}

fn model_binding(graph: &SceneGraph, node: NodeId) -> Result<Option<String>, String> {
    Ok(graph
        .component::<String>(node)
        .map_err(|error| error.to_string())?
        .filter(|id| !id.is_empty())
        .cloned())
}

/// Rejects non-finite world matrices on any live authored node.
pub(crate) fn validate_world_matrices(loaded: &LoadedScene) -> Result<(), String> {
    for (node, _, _) in loaded.graph.nodes() {
        let world = loaded
            .graph
            .world_matrix(node)
            .map_err(|error| format!("world matrix: {error}"))?;
        if !world.is_finite() {
            let identity = loaded
                .identity(node)
                .map_or_else(|| format!("{node:?}"), |id| id.0.clone());
            return Err(format!("non-finite world matrix on {identity}"));
        }
    }
    Ok(())
}

/// Authoring gameplay descriptor validation (liquid sources, controls, decals,
/// triggers, audio, UI, 2D/3D physics, behaviors and kinematic bodies).
pub(crate) fn validate_gameplay(loaded: &LoadedScene) -> Result<(), String> {
    voxy_gameplay::validate_authoring_game_descriptors(&loaded.graph, AUTHORING_CAPACITY)
        .map_err(|error| error.to_string())
}

/// Authoring navmesh polygon/link/destination validation against a resolver.
pub(crate) fn validate_navmesh_with(
    graph: &SceneGraph,
    resolve: impl Fn(&voxy_scene::ObjectId) -> Option<NodeId>,
) -> Result<(), String> {
    voxy_gameplay::validate_authoring_navmesh(graph, resolve).map_err(|error| error.to_string())
}

/// Authoring navmesh polygon/link/destination validation.
pub(crate) fn validate_navmesh(loaded: &LoadedScene) -> Result<(), String> {
    validate_navmesh_with(&loaded.graph, |id| loaded.resolve(id))
}

/// Authored directional light validation.
pub(crate) fn validate_lights(graph: &SceneGraph) -> Result<(), String> {
    crate::lighting_fields::validate_lights(graph).map_err(str::to_owned)
}

/// Directional shadow calibration and opaque caster validation.
pub(crate) fn validate_shadow_authoring(graph: &SceneGraph) -> Result<(), String> {
    crate::shadow_authoring::validate_scene(graph).map_err(|error| {
        format!("invalid editor.directional-shadow.v1 / editor.opaque-shadow-caster.v1: {error}")
    })
}

/// Physics joint descriptors and durable target resolution.
pub(crate) fn validate_physics_joints(loaded: &LoadedScene) -> Result<(), String> {
    voxy_gameplay::validate_physics_joints(&loaded.graph, |id| loaded.resolve(id))
        .map_err(|error| format!("invalid game.physics-joint.v1: {error}"))
}

/// Editor camera, material and light validation.
pub(crate) fn validate_editor_components(graph: &SceneGraph) -> Result<(), String> {
    if graph
        .components::<SceneMaterial>()
        .any(|(_, material)| !material.valid())
    {
        return Err("invalid editor.material.v1: tint must be finite 0..1 with alpha 1".into());
    }
    if graph
        .components::<DirectionalLight>()
        .any(|(_, light)| !light.valid())
    {
        return Err(
            "invalid editor.light.v1: direction must be nonzero and finite, color 0..1 and intensity 0..10"
                .into(),
        );
    }
    if graph
        .components::<EditorCamera>()
        .any(|(_, camera)| !camera.valid())
    {
        return Err("invalid editor.camera.v1: target, distance, yaw or pitch out of range".into());
    }
    Ok(())
}

/// Authored fog volume calibration.
pub(crate) fn validate_fog(graph: &SceneGraph) -> Result<(), String> {
    for (_, fog) in graph.components::<voxy_scene::FogVolume>() {
        fog.validate()
            .map_err(|error| format!("invalid scene.fog.v1: {error}"))?;
    }
    Ok(())
}

fn validate_character_descriptor_fields(graph: &SceneGraph) -> Result<(), String> {
    for (_, body) in graph.components::<CharacterBody>() {
        if body
            .half_extents
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0 || *value > 1e4)
            || !body.speed.is_finite()
            || !(0.0..=1000.0).contains(&body.speed)
            || !body.gravity.is_finite()
            || !(-1000.0..=0.0).contains(&body.gravity)
            || !body.jump_speed.is_finite()
            || !(0.0..=1000.0).contains(&body.jump_speed)
        {
            return Err(
                "invalid game.character.v1: half extents must be finite positive <= 1e4, speed 0..=1000, gravity -1000..=0 and jump speed 0..=1000"
                    .into(),
            );
        }
    }
    for (_, collider) in graph.components::<BoxCollider>() {
        if collider
            .half_extents
            .iter()
            .any(|value| !value.is_finite() || *value <= 0.0 || *value > 1e4)
        {
            return Err("invalid game.box.v1: half extents must be finite positive <= 1e4".into());
        }
    }
    Ok(())
}

/// Character body, box collider, NPC destination/route and hierarchy rules.
pub(crate) fn validate_character_physics(graph: &SceneGraph) -> Result<(), String> {
    validate_character_descriptor_fields(graph)?;
    CharacterPhysics::new(graph, AUTHORING_CAPACITY, AUTHORING_CAPACITY)
        .validate(graph)
        .map_err(|error| match error {
            PhysicsError::UnsupportedDynamicParent => {
                "invalid game.character.v1/game.box.v1: dynamic ancestors are unsupported".into()
            }
            other => format!("invalid character physics authoring: {other}"),
        })
}

/// Retarget profile descriptors plus target model host (and manifest presence
/// when project assets are supplied).
pub(crate) fn validate_retargets(
    graph: &SceneGraph,
    assets: Option<&AssetLocations>,
) -> Result<(), String> {
    for (node, profile) in graph.components::<ModelRetarget>() {
        profile
            .validate()
            .map_err(|error| format!("invalid editor.model-retarget.v1: {error}"))?;
        let target = model_binding(graph, node)?.ok_or(
            "invalid editor.model-retarget.v1: retarget profile requires a model owner (editor.model.v1)",
        )?;
        if let Some(assets) = assets {
            if assets.source(&AssetId(profile.source.clone())).is_none() {
                return Err(format!(
                    "invalid editor.model-retarget.v1: source asset {:?} is not in the project manifest",
                    profile.source
                ));
            }
            if assets.source(&AssetId(target.clone())).is_none() {
                return Err(format!(
                    "invalid editor.model-retarget.v1: target asset {target:?} is not in the project manifest"
                ));
            }
        }
    }
    Ok(())
}

/// Model animation, locomotion and foot placement descriptor and host rules
/// that do not need imported clip/bone data.
pub(crate) fn validate_animation_bindings(graph: &SceneGraph) -> Result<(), String> {
    for (node, animation) in graph.components::<ModelAnimation>() {
        model_binding(graph, node)?
            .ok_or("invalid editor.model-animation.v1: animation requires a model owner")?;
        animation
            .validate(None, None)
            .map_err(|error| format!("invalid editor.model-animation.v1: {error}"))?;
        if (animation.root_motion_rotation
            || animation.root_motion_axes.into_iter().any(|axis| axis))
            && graph
                .component::<CharacterBody>(node)
                .map_err(|error| error.to_string())?
                .is_none()
        {
            return Err("invalid editor.model-animation.v1: root motion requires a CharacterBody on the model owner".into());
        }
    }
    for (node, controller) in graph.components::<ModelLocomotion>() {
        controller
            .validate()
            .map_err(|error| format!("invalid editor.model-locomotion.v1: {error}"))?;
        graph
            .component::<ModelAnimation>(node)
            .map_err(|error| error.to_string())?
            .ok_or("invalid editor.model-locomotion.v1: locomotion requires a model animation component")?;
        locomotion::body_owner(graph, node)
            .map_err(|error| format!("invalid editor.model-locomotion.v1: {error}"))?;
        if graph
            .component::<crate::ModelPart>(node)
            .map_err(|error| error.to_string())?
            .is_some()
        {
            return Err("invalid editor.model-locomotion.v1: locomotion requires a logical model owner, not an imported hierarchy part".into());
        }
        model_binding(graph, node)?
            .ok_or("invalid editor.model-locomotion.v1: locomotion requires a model owner")?;
    }
    for (node, settings) in graph.components::<ModelFootPlacement>() {
        settings
            .validate()
            .map_err(|error| format!("invalid editor.foot-placement.v1: {error}"))?;
        if settings.feet.is_empty() {
            continue;
        }
        model_binding(graph, node)?
            .ok_or("invalid editor.foot-placement.v1: foot placement requires a model owner")?;
        if graph
            .component::<CharacterBody>(node)
            .map_err(|error| error.to_string())?
            .is_none()
        {
            return Err("invalid editor.foot-placement.v1: foot placement requires a CharacterBody on the model owner".into());
        }
    }
    Ok(())
}

/// Complete editor-owned authoring validation: descriptors, host bindings and
/// structural relationships that do not need a model catalog or GPU.
pub(crate) fn validate_authoring_components(
    loaded: &LoadedScene,
    assets: Option<&AssetLocations>,
) -> Result<(), String> {
    validate_navmesh(loaded)?;
    validate_physics_joints(loaded)?;
    validate_world_matrices(loaded)?;
    validate_character_physics(&loaded.graph)?;
    validate_shadow_authoring(&loaded.graph)?;
    validate_fog(&loaded.graph)?;
    validate_editor_components(&loaded.graph)?;
    validate_retargets(&loaded.graph, assets)?;
    validate_animation_bindings(&loaded.graph)?;
    Ok(())
}

/// Validates whole-component overrides in a raw prefab scene whose source
/// prefab assets are not available (for example `voxy check` outside a
/// project). Cross-object rules that depend on the base prefab or expansion
/// (shadow owner/light, retarget host/assets, navmesh references, gameplay
/// references) remain project-context checks.
pub(crate) fn validate_prefab_overrides(
    prefab_doc: &PrefabSceneDocument,
    registry: &ComponentRegistry,
) -> Result<(), String> {
    let mut objects = Vec::new();
    for instance in &prefab_doc.instances {
        for (target, override_) in &instance.overrides {
            let components = override_
                .components
                .iter()
                .filter_map(|(schema, value)| value.clone().map(|value| (schema.clone(), value)))
                .collect::<std::collections::BTreeMap<_, _>>();
            if components.is_empty() {
                continue;
            }
            objects.push(SceneObject {
                id: voxy_scene::instance_object_id(&instance.id, target),
                parent: None,
                name: String::new(),
                active: true,
                translation: [0.; 3],
                precise_translation_bits: None,
                rotation: [0., 0., 0., 1.],
                scale: [1.; 3],
                components,
            });
        }
    }
    if objects.is_empty() {
        return Ok(());
    }
    let document = SceneDocument {
        version: prefab_doc.version,
        objects,
    };
    let loaded = document
        .load(registry, crate::scene_limits::OBJECTS)
        .map_err(|error| format!("prefab override: {error}"))?;
    let graph = &loaded.graph;
    validate_editor_components(graph).map_err(|error| format!("prefab override: {error}"))?;
    validate_fog(graph).map_err(|error| format!("prefab override: {error}"))?;
    validate_character_descriptor_fields(graph)
        .map_err(|error| format!("prefab override: {error}"))?;
    for (_, profile) in graph.components::<ModelRetarget>() {
        profile.validate().map_err(|error| {
            format!("prefab override: invalid editor.model-retarget.v1: {error}")
        })?;
    }
    for (_, animation) in graph.components::<ModelAnimation>() {
        animation.validate(None, None).map_err(|error| {
            format!("prefab override: invalid editor.model-animation.v1: {error}")
        })?;
    }
    for (_, controller) in graph.components::<ModelLocomotion>() {
        controller.validate().map_err(|error| {
            format!("prefab override: invalid editor.model-locomotion.v1: {error}")
        })?;
    }
    for (_, settings) in graph.components::<ModelFootPlacement>() {
        settings.validate().map_err(|error| {
            format!("prefab override: invalid editor.foot-placement.v1: {error}")
        })?;
    }
    Ok(())
}

/// Full fail-fast validation of a loaded authored scene, shared by MCP edits
/// and the `project_validate` authoring report.
pub(crate) fn validate_loaded_scene(
    loaded: &LoadedScene,
    assets: Option<&AssetLocations>,
) -> Result<(), String> {
    validate_world_matrices(loaded)
        .map_err(|error| format!("scene authoring validation failed: {error}"))?;
    validate_gameplay(loaded)
        .map_err(|error| format!("scene gameplay validation failed: {error}"))?;
    validate_navmesh(loaded)
        .map_err(|error| format!("scene navmesh validation failed: {error}"))?;
    validate_lights(&loaded.graph)
        .map_err(|error| format!("scene lighting validation failed: {error}"))?;
    validate_authoring_components(loaded, assets)
        .map_err(|error| format!("scene authoring validation failed: {error}"))?;
    Ok(())
}

/// Categorized issues for `project_validate`: gameplay/navmesh remain in the
/// existing `gameplayIssue` field, lights in `lightIssue`, and
/// `authoringIssue` carries the shared fail-fast authoring validation error.
pub(crate) fn project_report(
    loaded: &LoadedScene,
    assets: Option<&AssetLocations>,
) -> AuthoringReport {
    let gameplay = validate_gameplay(loaded)
        .and_then(|()| validate_navmesh(loaded))
        .err();
    let light = validate_lights(&loaded.graph).err();
    let authoring = validate_loaded_scene(loaded, assets).err();
    AuthoringReport {
        gameplay,
        light,
        authoring,
    }
}

/// Full fail-fast candidate validation used by MCP scene/component edits.
pub(crate) fn validate_candidate(
    document: &SceneDocument,
    registry: &ComponentRegistry,
    assets: Option<&AssetLocations>,
) -> Result<(), String> {
    let loaded = document
        .load(registry, crate::scene_limits::OBJECTS)
        .map_err(|error| format!("scene validation failed: {error}"))?;
    validate_loaded_scene(&loaded, assets)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::{FogVolume, SceneGraph};

    fn loaded(json: &str) -> LoadedScene {
        let registry = crate::model_registry().unwrap();
        SceneDocument::from_json(json)
            .unwrap()
            .load(&registry, crate::scene_limits::OBJECTS)
            .unwrap()
    }

    #[test]
    fn shared_validation_rejects_programmatic_fog_and_binding_violations() {
        let mut graph = SceneGraph::new(4);
        let node = graph.spawn(None, Default::default()).unwrap();
        graph
            .insert_component(
                node,
                FogVolume {
                    size: [0.; 3],
                    ..FogVolume::default()
                },
            )
            .unwrap();
        assert!(validate_fog(&graph).unwrap_err().contains("scene.fog.v1"));

        let root_motion = loaded(
            r#"{"version":1,"objects":[{"id":"m","parent":null,"name":"M","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"editor.model.v1":"mesh","editor.model-animation.v1":{"clip":0,"speed":1.0,"root_motion_axes":[true,false,false]}}}]}"#,
        );
        let error = validate_animation_bindings(&root_motion.graph).unwrap_err();
        assert!(error.contains("root motion"), "{error}");

        let locomotion = loaded(
            r#"{"version":1,"objects":[{"id":"m","parent":null,"name":"M","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"editor.model.v1":"mesh","editor.model-animation.v1":{"clip":0,"speed":1.0},"editor.model-locomotion.v1":{"idle":"a","moving":"b","rising":"c","falling":"d","speed_threshold":-1.0,"transition_seconds":0.1}}}]}"#,
        );
        let error = validate_animation_bindings(&locomotion.graph).unwrap_err();
        assert!(error.contains("editor.model-locomotion.v1"), "{error}");
    }

    #[test]
    fn editor_authoring_validation_rejects_bad_navmesh_links_and_accepts_valid_ones() {
        let temp = crate::project_prefab_tests::Temp::new();
        let model = temp.0.join("mesh.obj");
        std::fs::write(&model, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mut app = crate::App::new(&model, false).unwrap();
        let scene = |target: &str| {
            SceneDocument::from_json(&format!(
                r#"{{"version":1,"objects":[
                    {{"id":"poly-a","parent":null,"name":"A","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{{"game.nav-polygon.v1":{{"vertices":[[0,0,0],[1,0,0],[1,0,1],[0,0,1]]}}}}}},
                    {{"id":"poly-b","parent":null,"name":"B","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{{"game.nav-polygon.v1":{{"vertices":[[2,0,0],[3,0,0],[3,0,1],[2,0,1]]}}}}}},
                    {{"id":"prop","parent":null,"name":"Prop","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{{}}}},
                    {{"id":"link","parent":null,"name":"Link","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{{"game.nav-mesh-link.v1":{{"from":"poly-a","to":"{target}","midpoint":[1.5,0,0.5],"cost":1.0,"bidirectional":true}}}}}}
                ]}}"#
            ))
            .unwrap()
        };
        let error = app
            .validate_authoring_document(&scene("prop"))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("navigation mesh link target")
                || error.contains("game.nav-mesh-link.v1"),
            "{error}"
        );
        app.validate_authoring_document(&scene("poly-b")).unwrap();
        app.stop_workers().unwrap();
    }
}
