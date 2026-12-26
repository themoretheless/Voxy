use glam::{Mat4, Vec3};
use std::{collections::BTreeMap, sync::Arc};
use voxy_animation::AnimatorFrame;
use voxy_assets::AssetId;
use voxy_gameplay::FootContactSettings;
use voxy_gameplay::{BoxCollider, CharacterBody, CharacterPhysics, player_input};
use voxy_model::ModelAsset;
use voxy_model_runtime::foot_placement::{FootBinding, FootContactKey, ModelFootPlacement};
use voxy_scene::{SceneGraph, Transform};

fn model_bytes() -> Vec<u8> {
    let original = gltf::binary::Glb::from_slice(include_bytes!(
        "../../../voxy_render/examples/assets/animated-triangle.glb"
    ))
    .unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&original.json).unwrap();
    json["nodes"] = serde_json::json!([
        {"name":"hip","translation":[0.,0.5,0.],"children":[1,3]},
        {"name":"knee","translation":[0.25,-0.7,0.],"children":[2]},
        {"name":"foot","translation":[-0.25,-0.7,0.]},
        {"mesh":0,"skin":0}
    ]);
    json["skins"][0]["joints"] = serde_json::json!([0, 1, 2]);
    json["animations"] = serde_json::json!([]);

    gltf::binary::Glb {
        header: original.header,
        json: serde_json::to_vec(&json).unwrap().into(),
        bin: original.bin,
    }
    .to_vec()
    .unwrap()
}

fn model() -> Arc<ModelAsset> {
    Arc::new(ModelAsset::parse(&model_bytes(), &[], voxy_model::ModelLimits::default()).unwrap())
}

fn settings() -> ModelFootPlacement {
    ModelFootPlacement {
        feet: vec![FootBinding {
            bones: ["hip".into(), "knee".into(), "foot".into()],
            sole_offset: [0., -0.1, 0.],
            sole_up: [0., 1., 0.],
            orientation: Default::default(),
            pole: [1., 0., 0.],
            plant: true,
            weight: 1.,
            contact: FootContactSettings::default(),
            contact_curve: vec![],
            clip_contact_curves: Default::default(),
            clip_pivot_keys: Default::default(),
            support_geometry: None,
        }],
    }
}

fn sole(model: &ModelAsset, frame: &AnimatorFrame, actor: Mat4) -> Vec3 {
    let mut globals: Vec<Mat4> = Vec::new();
    for (local, joint) in frame.pose.local().iter().zip(model.skeleton.joints()) {
        globals.push(
            joint
                .parent
                .map_or(local.matrix(), |p| globals[usize::from(p)] * local.matrix()),
        );
    }
    actor.transform_point3(globals[2].transform_point3(Vec3::new(0., -0.1, 0.)))
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn fixed_play_candidates_keep_sole_on_anchor_and_failures_preserve_frame_and_clock() {
    let model = model();
    let mut scene = SceneGraph::new(8);
    let owner = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::Y,
                ..Default::default()
            },
        )
        .unwrap();
    let asset = AssetId("feet".into());
    scene
        .insert_component(
            owner,
            crate::ModelInstance {
                asset: asset.clone(),
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            crate::ModelAnimation {
                clip: None,
                ..Default::default()
            },
        )
        .unwrap();
    scene.insert_component(owner, settings()).unwrap();
    scene
        .insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1, 1., 0.1],
                ..Default::default()
            },
        )
        .unwrap();
    let floor = scene
        .spawn(
            None,
            Transform {
                translation: -Vec3::Y * 0.1,
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            floor,
            BoxCollider {
                half_extents: [4., 0.1, 4.],
            },
        )
        .unwrap();
    let models = BTreeMap::from([(asset, model.clone())]);
    let mut runtime = crate::animation_runtime::AnimationRuntime::default();
    let mut physics = CharacterPhysics::new(&scene, 4, 4);
    let mut input = player_input().unwrap();
    for _ in 0..4 {
        let candidate = runtime.prepare(&scene, &models, 1. / 60.).unwrap();
        let (_, corrected) = physics
            .fixed_step_with_preparation(
                &mut scene,
                &mut input,
                1. / 60.,
                &[(owner, Vec3::X * 0.03)],
                &[],
                |preview, budget| candidate.clone().prepare_accepted_pose(preview, budget),
            )
            .unwrap();
        runtime = corrected;
        let point = sole(
            &model,
            &runtime.frame(owner, &model).unwrap(),
            scene.world_matrix(owner).unwrap(),
        );
        assert!(
            point.abs_diff_eq(Vec3::new(0.03, 0., 0.), 3e-6),
            "{point:?}"
        );
    }
    let frame = runtime.frame(owner, &model).unwrap();
    let frame_json = frame
        .checkpoint(&model.skeleton, 1024 * 1024)
        .unwrap()
        .to_json(1024 * 1024)
        .unwrap();
    let fresh_model = self::model();
    let restored_frame =
        voxy_animation::AnimatorFrameCheckpoint::from_json(&frame_json, 1024 * 1024)
            .unwrap()
            .prepare(&fresh_model.skeleton, 1024 * 1024)
            .unwrap();
    assert_eq!(
        restored_frame
            .checkpoint(&fresh_model.skeleton, 1024 * 1024)
            .unwrap()
            .to_json(1024 * 1024)
            .unwrap(),
        frame_json
    );
    assert_eq!(
        sole(&model, &frame, scene.world_matrix(owner).unwrap())
            .to_array()
            .map(f32::to_bits),
        sole(
            &fresh_model,
            &restored_frame,
            scene.world_matrix(owner).unwrap()
        )
        .to_array()
        .map(f32::to_bits)
    );
    let serial = runtime.serial();
    let pose = scene.local(owner).unwrap();
    physics = physics.with_angular_trajectory_query_budget(1).unwrap();
    let second = scene
        .spawn(
            None,
            Transform {
                translation: Vec3::new(10., -0.1, 0.),
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            second,
            BoxCollider {
                half_extents: [1., 0.1, 1.],
            },
        )
        .unwrap();
    // Force fresh acquisition to scan two surfaces with one remaining query.
    scene
        .component_mut::<ModelFootPlacement>(owner)
        .unwrap()
        .unwrap()
        .feet[0]
        .contact
        .probe_lift += 0.01;
    let candidate = runtime.prepare(&scene, &models, 1. / 60.).unwrap();
    assert!(
        physics
            .fixed_step_with_preparation(
                &mut scene,
                &mut input,
                1. / 60.,
                &[],
                &[],
                |preview, budget| candidate.clone().prepare_accepted_pose(preview, budget)
            )
            .is_err()
    );
    assert_eq!(scene.local(owner).unwrap(), pose);
    assert_eq!(runtime.serial(), serial);
    assert!(Arc::ptr_eq(&frame, &runtime.frame(owner, &model).unwrap()));
    runtime.clear();
    assert!(runtime.frame(owner, &model).is_none());
    let mut registry = crate::model_registry().unwrap();
    // Durable authored settings contain names/settings, never live support IDs.
    let encoded = serde_json::to_string(&settings()).unwrap();
    assert_eq!(
        serde_json::from_str::<ModelFootPlacement>(&encoded).unwrap(),
        settings()
    );
    let _ = &mut registry;
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn ordinary_app_play_applies_foot_ik_and_stop_restores_authored_settings() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("voxy-foot-play-{}-{unique}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("foot.glb");
    std::fs::write(&path, model_bytes()).unwrap();
    let mut app = crate::App::new(&path, false).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .is_none()
    {
        app.tick().unwrap();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.edit_key(winit::keyboard::KeyCode::KeyD).unwrap();
    let owner = app.instances[0];
    let floor = app.instances[1];
    app.scene
        .set_local(
            owner,
            Transform {
                translation: Vec3::Y,
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .set_local(
            floor,
            Transform {
                translation: -Vec3::Y * 0.1,
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .insert_component(
            owner,
            CharacterBody {
                half_extents: [0.1, 1., 0.1],
                speed: 1.8,
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .insert_component(
            floor,
            BoxCollider {
                half_extents: [4., 0.1, 4.],
            },
        )
        .unwrap();
    app.scene
        .insert_component(
            owner,
            crate::ModelAnimation {
                clip: None,
                ..Default::default()
            },
        )
        .unwrap();
    app.scene.insert_component(owner, settings()).unwrap();
    app.commit_authoring().unwrap();
    let authored = app.authoring_document().unwrap();
    let members = crate::component_fields::fields(&authored.objects[0]).unwrap();
    for (path, value) in [
        ("/feet/0/weight", "2"),
        ("/feet/0/sole_up/1", "0"),
        ("/feet/0/contact/release_distance", "0.01"),
        ("/feet/0/contact/probe_lift", "-1"),
        ("/feet/0/bones/2", "missing-foot"),
        ("/feet/0/orientation", "unknown"),
    ] {
        let field = members
            .iter()
            .position(|field| field.schema == "editor.foot-placement.v1" && field.path == path)
            .unwrap();
        assert!(app.edit_component_field(field, value).is_err(), "{path}");
        assert_eq!(app.authoring_document().unwrap(), authored);
        assert_eq!(app.authoring.history.as_ref().unwrap().current(), &authored);
    }
    app.toggle_play().unwrap();
    let owner = app.instances[0];
    let model = app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .unwrap()
        .value()
        .animated
        .as_ref()
        .unwrap()
        .clone();
    app.play
        .player_input
        .event(voxy_gameplay::RIGHT, 1.)
        .unwrap();
    for _ in 0..4 {
        app.advance_game(1. / 60.).unwrap();
        let frame = app.play.animations.frame(owner, &model).unwrap();
        let point = sole(&model, &frame, app.scene.world_matrix(owner).unwrap());
        assert!(
            point.abs_diff_eq(Vec3::new(0.03, 0., 0.), 4e-6),
            "{point:?}"
        );
    }
    assert!(app.scene.local(owner).unwrap().translation.x > 0.1);
    app.toggle_play().unwrap();
    assert_eq!(app.authoring_document().unwrap(), authored);
    assert_eq!(app.play.animations.serial(), 0);
    app.stop_workers().unwrap();
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn authoring_clip_switch_requires_contact_mapping_and_preserves_history_on_rejection() {
    let original = gltf::binary::Glb::from_slice(include_bytes!(
        "../../../voxy_render/examples/assets/foot-contact.glb"
    ))
    .unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&original.json).unwrap();
    let mut clip = json["animations"][0].clone();
    json["animations"][0]["name"] = serde_json::json!("walk");
    clip["name"] = serde_json::json!("jump");
    json["animations"].as_array_mut().unwrap().push(clip);
    let bytes = gltf::binary::Glb {
        header: original.header,
        json: serde_json::to_vec(&json).unwrap().into(),
        bin: original.bin,
    }
    .to_vec()
    .unwrap();
    let root = std::env::temp_dir().join(format!(
        "voxy-foot-clip-admission-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("foot.glb");
    std::fs::write(&path, bytes).unwrap();
    let mut app = crate::App::new(&path, false).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .is_none()
    {
        app.tick().unwrap();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let owner = app.instances[0];
    app.scene
        .insert_component(owner, CharacterBody::default())
        .unwrap();
    app.scene
        .insert_component(owner, crate::ModelAnimation::default())
        .unwrap();
    let mut contact = settings();
    contact.feet[0].clip_contact_curves.insert(
        "walk".into(),
        vec![
            FootContactKey {
                phase: 0.,
                weight: 1.,
            },
            FootContactKey {
                phase: 1.,
                weight: 1.,
            },
        ],
    );
    app.scene.insert_component(owner, contact.clone()).unwrap();
    app.commit_authoring().unwrap();
    let before = app.authoring_document().unwrap();
    app.validate_authoring_document(&before).unwrap();
    let fields = crate::component_fields::fields(&before.objects[0]).unwrap();
    let index = fields
        .iter()
        .position(|f| f.schema == "editor.model-animation.v1" && f.path == "/clip")
        .unwrap();
    assert!(app.edit_component_field(index, "1").is_err());
    assert_eq!(app.authoring_document().unwrap(), before);
    assert_eq!(app.authoring.history.as_ref().unwrap().current(), &before);
    contact.feet[0].clip_contact_curves.insert(
        "jump".into(),
        vec![
            FootContactKey {
                phase: 0.,
                weight: 0.,
            },
            FootContactKey {
                phase: 1.,
                weight: 0.,
            },
        ],
    );
    app.scene.insert_component(owner, contact).unwrap();
    app.commit_authoring().unwrap();
    let after_mapping = app.authoring_document().unwrap();
    let fields = crate::component_fields::fields(&after_mapping.objects[0]).unwrap();
    let index = fields
        .iter()
        .position(|f| f.schema == "editor.model-animation.v1" && f.path == "/clip")
        .unwrap();
    app.edit_component_field(index, "1").unwrap();
    assert_eq!(
        app.scene
            .component::<crate::ModelAnimation>(app.instances[0])
            .unwrap()
            .unwrap()
            .clip,
        Some(1)
    );
    app.stop_workers().unwrap();
    drop(app);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn scene_physics_input_and_animation_checkpoint_continue_solved_foot_together() {
    use voxy_gameplay::{GameplayCheckpoint, GameplayCheckpointLimits, PreparedGameplayCheckpoint};
    use voxy_scene::{LoadedScene, ObjectId, SceneDocument, SceneSimulation, SimulationLimits};
    fn animated_model() -> Arc<ModelAsset> {
        let mut asset = (*self::model()).clone();
        for name in ["walk", "jump", "land"] {
            asset.animations.push(Arc::new(
                voxy_animation::AnimationClip::new(
                    name,
                    1.,
                    voxy_animation::Playback::Loop,
                    vec![voxy_animation::JointTrack::default(); asset.skeleton.joints().len()],
                    &asset.skeleton,
                )
                .unwrap(),
            ));
        }
        Arc::new(asset)
    }
    let mut registry = crate::editor_component_registry().unwrap();
    crate::register_game_checkpoint_components(&mut registry).unwrap();
    let mut loaded = SceneDocument::from_json(r#"{"version":1,"objects":[]}"#)
        .unwrap()
        .load(&registry, 8)
        .unwrap();
    let hero = loaded
        .graph
        .spawn(
            None,
            Transform {
                translation: Vec3::Y,
                ..Default::default()
            },
        )
        .unwrap();
    loaded.identify(hero, ObjectId("hero".into())).unwrap();
    loaded
        .graph
        .insert_component(
            hero,
            crate::ModelInstance {
                asset: AssetId("feet".into()),
            },
        )
        .unwrap();
    loaded
        .graph
        .insert_component(
            hero,
            crate::ModelAnimation {
                clip: Some(0),
                transition_seconds: 0.5,
                ..Default::default()
            },
        )
        .unwrap();
    let mut feet_settings = settings();
    for (name, weight) in [("walk", 1.), ("jump", 0.), ("land", 1.)] {
        feet_settings.feet[0].clip_contact_curves.insert(
            name.into(),
            vec![
                FootContactKey { phase: 0., weight },
                FootContactKey { phase: 1., weight },
            ],
        );
    }
    loaded.graph.insert_component(hero, feet_settings).unwrap();
    loaded
        .graph
        .insert_component(
            hero,
            CharacterBody {
                half_extents: [0.1, 1., 0.1],
                ..Default::default()
            },
        )
        .unwrap();
    let floor = loaded
        .graph
        .spawn(
            None,
            Transform {
                translation: -Vec3::Y * 0.1,
                ..Default::default()
            },
        )
        .unwrap();
    loaded.identify(floor, ObjectId("floor".into())).unwrap();
    loaded
        .graph
        .insert_component(
            floor,
            BoxCollider {
                half_extents: [4., 0.1, 4.],
            },
        )
        .unwrap();
    let limits = GameplayCheckpointLimits {
        simulation: SimulationLimits {
            fixed_step: 1. / 60.,
            max_steps: 4,
            max_behaviors: 8,
            max_commands: 16,
        },
        scene_capacity: 8,
        max_bodies: 4,
        max_colliders: 4,
        max_actions: 131,
        max_bindings: 5,
        max_bytes: 4 * 1024 * 1024,
    };
    let physics = CharacterPhysics::new(&loaded.graph, 4, 4);
    let simulation = SceneSimulation::new(&loaded.graph, limits.simulation).unwrap();
    let mut game = PreparedGameplayCheckpoint {
        scene: loaded,
        physics,
        simulation,
        input: player_input().unwrap(),
        fixed_ticks: 0,
    };
    let model = animated_model();
    let models = BTreeMap::from([(AssetId("feet".into()), model.clone())]);
    let mut animations = crate::animation_runtime::AnimationRuntime::default();
    fn advance(
        game: &mut PreparedGameplayCheckpoint,
        animations: &mut crate::animation_runtime::AnimationRuntime,
        models: &BTreeMap<AssetId, Arc<ModelAsset>>,
        elapsed: f64,
    ) {
        let owner = game.scene.resolve(&ObjectId("hero".into())).unwrap();
        let PreparedGameplayCheckpoint {
            scene,
            simulation,
            physics,
            input,
            fixed_ticks,
        } = game;
        simulation
            .advance_with(&mut scene.graph, elapsed, |graph, step| {
                let candidate = animations.prepare_wall(graph, models, step)?;
                let (_, accepted) = physics
                    .fixed_step_with_preparation(
                        graph,
                        input,
                        step,
                        &[(owner, Vec3::X * 0.002)],
                        &[],
                        |preview, budget| candidate.clone().prepare_accepted_pose(preview, budget),
                    )
                    .map_err(|e| match e {
                        voxy_gameplay::CharacterTickError::Physics(e) => {
                            crate::EditorError::from(e)
                        }
                        voxy_gameplay::CharacterTickError::Preparation(e) => e.into(),
                    })?;
                *animations = accepted;
                *fixed_ticks += 1;
                Ok::<_, crate::EditorError>(())
            })
            .unwrap();
    }
    fn capture(
        runtime: &crate::animation_runtime::AnimationRuntime,
        scene: &LoadedScene,
        model: &Arc<ModelAsset>,
    ) -> String {
        runtime
            .checkpoint(
                &scene.graph,
                |n| scene.identity(n).cloned(),
                |m| Arc::ptr_eq(m, model).then(|| "feet-v1".into()),
                |clip, _| {
                    model
                        .animations
                        .iter()
                        .position(|c| Arc::ptr_eq(c, clip))
                        .map(|i| format!("feet-clip-{i}"))
                },
                4 * 1024 * 1024,
            )
            .unwrap()
            .to_json(4 * 1024 * 1024)
            .unwrap()
    }
    for tick in 0..4 {
        if tick == 1 || tick == 2 {
            game.scene
                .graph
                .component_mut::<crate::ModelAnimation>(hero)
                .unwrap()
                .unwrap()
                .clip = Some(tick);
        }
        advance(&mut game, &mut animations, &models, 0.019);
    }
    let saved_game = game.checkpoint(&registry, "combined-v1", limits).unwrap();
    let saved_animation = capture(&animations, &game.scene, &model);
    let saved_state: serde_json::Value = serde_json::from_str(&saved_animation).unwrap();
    assert_eq!(saved_state["poses"]["entries"].as_array().unwrap().len(), 1);
    let owner = &saved_state["owners"][0];
    assert_eq!(
        owner["playback"]["animator"]["fade"]["pose_key"],
        owner["playback"]["frozen_key"][0]
    );
    assert_eq!(
        owner["playback"]["frozen_key"][0],
        owner["feet"]["feet"][0]["frozen"][0]
    );
    assert_ne!(
        owner["feet"]["feet"][0]["last_weight"],
        owner["feet"]["feet"][0]["frozen"][1]
    );

    let game_json = saved_game.to_json(limits.max_bytes).unwrap();
    let mut resumed = GameplayCheckpoint::from_json(&game_json, limits.max_bytes)
        .unwrap()
        .prepare(
            &registry,
            &voxy_scene::BehaviorCheckpointRegistry::default(),
            "combined-v1",
            limits,
        )
        .unwrap();
    let new_model = animated_model();
    let new_models = BTreeMap::from([(AssetId("feet".into()), new_model.clone())]);
    let saved = crate::animation_runtime::checkpoint::AnimationRuntimeCheckpoint::from_json(
        &saved_animation,
        limits.max_bytes,
    )
    .unwrap();
    let mut restored = saved
        .prepare(
            &resumed.scene.graph,
            |id| resumed.scene.resolve(id),
            |key| (key == "feet-v1").then(|| new_model.clone()),
            |key| {
                new_model
                    .animations
                    .iter()
                    .enumerate()
                    .find(|(i, _)| key == format!("feet-clip-{i}"))
                    .map(|(_, c)| (c.clone(), None))
            },
            limits.max_bytes,
        )
        .unwrap();
    assert_eq!(
        capture(&restored, &resumed.scene, &new_model),
        saved_animation
    );
    for frame in 0..120 {
        let elapsed = [0.003, 0.021, 0.037][frame % 3];
        advance(&mut game, &mut animations, &models, elapsed);
        advance(&mut resumed, &mut restored, &new_models, elapsed);
        assert_eq!(
            game.checkpoint(&registry, "combined-v1", limits)
                .unwrap()
                .to_json(limits.max_bytes)
                .unwrap(),
            resumed
                .checkpoint(&registry, "combined-v1", limits)
                .unwrap()
                .to_json(limits.max_bytes)
                .unwrap()
        );
        assert_eq!(
            capture(&animations, &game.scene, &model),
            capture(&restored, &resumed.scene, &new_model)
        );
    }
}
