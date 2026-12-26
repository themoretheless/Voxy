use crate::{ModelAnimation, ModelInstance};
use glam::Vec3;
use std::sync::Arc;
use voxy_assets::AssetId;
use voxy_scene::{NodeId, SceneGraph};

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn editor_play_drives_root_motion_through_wall_and_preserves_failed_tick() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../voxy_render/examples/assets/animated-triangle.glb");
    let mut app = crate::App::new(&source, false).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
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
    let wall = app.instances[1];
    app.scene
        .insert_component(
            owner,
            voxy_gameplay::CharacterBody {
                speed: 0.,
                gravity: 0.,
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .insert_component(
            owner,
            ModelAnimation {
                root_motion_axes: [true, false, false],
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .insert_component(wall, voxy_gameplay::BoxCollider::default())
        .unwrap();
    app.scene
        .insert_component(
            wall,
            ModelAnimation {
                speed: 0.,
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .set_local(
            wall,
            voxy_scene::Transform {
                translation: app.scene.local(owner).unwrap().translation + Vec3::X * 0.15,
                ..Default::default()
            },
        )
        .unwrap();
    app.commit_authoring().unwrap();
    let authored = app.authoring_document().unwrap();
    app.toggle_play().unwrap();
    let owner = app.instances[0];
    let wall = app.instances[1];
    let model = app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .unwrap()
        .value()
        .animated
        .as_ref()
        .unwrap()
        .clone();
    app.advance_game(0.).unwrap();
    assert_eq!(app.play.animations.serial(), 0);
    for _ in 0..12 {
        app.advance_game(1. / 60.).unwrap();
    }
    assert!(
        (app.scene.local(owner).unwrap().translation.x - 0.05).abs() < 1e-5,
        "position={:?} serial={}",
        app.scene.local(owner).unwrap().translation,
        app.play.animations.serial()
    );
    let frame = app.play.animations.frame(owner, &model).unwrap();
    assert_eq!(frame.pose.local()[0].translation, Vec3::ZERO);
    for _ in 0..20 {
        app.advance_game(0.).unwrap();
    }
    assert_eq!(app.play.animations.serial(), 12);
    assert!(Arc::ptr_eq(
        &frame,
        &app.play.animations.frame(owner, &model).unwrap()
    ));
    app.scene
        .component_mut::<voxy_gameplay::BoxCollider>(wall)
        .unwrap()
        .unwrap()
        .half_extents[0] = f32::NAN;
    app.play
        .player_input
        .event(voxy_gameplay::JUMP, 1.)
        .unwrap();
    assert!(app.advance_game(1. / 60.).is_err());
    assert_eq!(app.play.animations.serial(), 12);
    assert!(Arc::ptr_eq(
        &frame,
        &app.play.animations.frame(owner, &model).unwrap()
    ));
    assert!(app.play.player_input.state("jump").unwrap().pressed);
    app.scene
        .component_mut::<voxy_gameplay::BoxCollider>(wall)
        .unwrap()
        .unwrap()
        .half_extents[0] = 0.05;
    app.advance_game(1. / 60.).unwrap();
    assert_eq!(app.play.animations.serial(), 13);
    #[derive(Debug)]
    struct FailSecondTick(u8);
    impl voxy_scene::Behavior for FailSecondTick {
        fn fixed_update(&mut self, scene: &mut SceneGraph, owner: NodeId, _: f64) {
            self.0 += 1;
            if self.0 == 2 {
                scene
                    .component_mut::<voxy_gameplay::BoxCollider>(owner)
                    .unwrap()
                    .unwrap()
                    .half_extents[0] = f32::NAN;
            }
        }
    }
    app.play
        .simulation
        .as_mut()
        .unwrap()
        .attach(&mut app.scene, wall, FailSecondTick(0))
        .unwrap();
    assert!(app.advance_game(0.05).is_err());
    assert_eq!(app.play.animations.serial(), 14);
    assert_eq!(app.play.simulation_ticks, 14);
    app.toggle_play().unwrap();
    assert_eq!(app.play.animations.serial(), 0);
    assert!(app.play.animations.frame(owner, &model).is_none());
    assert_eq!(app.authoring_document().unwrap(), authored);
    app.stop_workers().unwrap();
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn editor_expanded_rig_scene_survives_history_save_load_play_and_stop() {
    let directory = std::env::temp_dir().join(format!(
        "voxy-rig-owner-scene-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    let source = directory.join("model.gltf");
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../artifacts/rig-constant-parents-2026-10-03");
    std::fs::copy(fixture.join("rig.gltf"), &source).unwrap();
    std::fs::copy(fixture.join("rig.bin"), directory.join("rig.bin")).unwrap();
    let scene_path = directory.join("scene.json");
    let manifest = directory.join("assets.json");
    std::fs::write(&manifest, r#"{"version":1,"assets":[{"asset":"model.gltf","source":"model.gltf"},{"asset":"static.gltf","source":"static.gltf"}]}"#).unwrap();
    let mut app =
        crate::App::from_manifest(&manifest, AssetId("model.gltf".into()), false).unwrap();
    app.configure_scene(&scene_path).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .is_none()
    {
        app.tick().unwrap();
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for _ in 1..50 {
        app.edit_key(winit::keyboard::KeyCode::KeyD).unwrap();
    }
    // Skeletal resources retain their internal skeleton; expand a static hierarchy
    // beside the independent rigs through the actual editor command.
    let mut static_doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&source).unwrap()).unwrap();
    static_doc.as_object_mut().unwrap().remove("animations");
    static_doc.as_object_mut().unwrap().remove("skins");
    for node in static_doc["nodes"].as_array_mut().unwrap() {
        node.as_object_mut().unwrap().remove("skin");
    }
    for mesh in static_doc["meshes"].as_array_mut().unwrap() {
        for primitive in mesh["primitives"].as_array_mut().unwrap() {
            let attributes = primitive["attributes"].as_object_mut().unwrap();
            attributes.remove("JOINTS_0");
            attributes.remove("WEIGHTS_0");
        }
    }
    for index in 3..100 {
        static_doc["nodes"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"name":format!("part-{index}")}));
        static_doc["nodes"][2]["children"]
            .as_array_mut()
            .unwrap()
            .push(index.into());
    }
    std::fs::write(
        directory.join("static.gltf"),
        serde_json::to_vec(&static_doc).unwrap(),
    )
    .unwrap();
    app.edit_key(winit::keyboard::KeyCode::KeyD).unwrap();
    let owner = app.instances[app.selected];
    let static_id = AssetId("static.gltf".into());
    app.scene
        .insert_component(
            owner,
            ModelInstance {
                asset: static_id.clone(),
            },
        )
        .unwrap();
    app.commit_authoring().unwrap();
    app.reload.insert(static_id.clone());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while app.catalog.snapshot(&static_id).is_none() {
        app.tick().unwrap();
        assert!(std::time::Instant::now() < deadline, "{:?}", app.error);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.scene
        .insert_component(
            app.instances[0],
            ModelAnimation {
                events: vec![crate::ModelAnimationEvent {
                    name: "saved-step".into(),
                    phase: 0.001,
                }],
                ..Default::default()
            },
        )
        .unwrap();
    app.expand_model().unwrap();
    let authored = app.authoring_document().unwrap();
    assert_eq!(authored.objects.len(), 151);
    app.edit_key(winit::keyboard::KeyCode::KeyZ).unwrap();
    assert_eq!(app.authoring_document().unwrap().objects.len(), 51);
    app.edit_key(winit::keyboard::KeyCode::KeyY).unwrap();
    assert_eq!(app.authoring_document().unwrap(), authored);
    app.save_authoring().unwrap();
    app.load_authoring().unwrap();
    assert_eq!(app.authoring_document().unwrap(), authored);
    app.tick().unwrap(); // Exercise ordinary scene extraction above the former 128 cap.
    app.toggle_play().unwrap();
    #[derive(Debug)]
    struct EventListener(std::sync::Arc<std::sync::Mutex<Vec<(NodeId, String)>>>);
    impl voxy_scene::Behavior for EventListener {
        fn animation_event(&mut self, _: &mut SceneGraph, owner: NodeId, name: &str, _: f64) {
            self.0.lock().unwrap().push((owner, name.into()));
        }
    }
    let delivered = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let event_owner = app.instances[0];
    app.play
        .simulation
        .as_mut()
        .unwrap()
        .attach(
            &mut app.scene,
            event_owner,
            EventListener(delivered.clone()),
        )
        .unwrap();

    for _ in 0..3 {
        app.advance_game(1. / 60.).unwrap();
    }
    assert_eq!(
        *delivered.lock().unwrap(),
        vec![(event_owner, "saved-step".into())]
    );
    assert!(app.play.animations.take_events().is_empty());
    assert_eq!(app.play.animations.owner_count(), 50);
    assert_eq!(app.play.animations.serial(), 3);
    let model = app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .unwrap()
        .value()
        .animated
        .as_ref()
        .unwrap()
        .clone();
    let animated_owners: Vec<_> = app
        .scene
        .components::<ModelInstance>()
        .filter(|(_, instance)| {
            instance.asset == app.id.as_ref().expect("model-only fixture").clone()
        })
        .map(|(owner, _)| owner)
        .collect();
    assert_eq!(animated_owners.len(), 50);
    for owner in animated_owners {
        assert!(
            (app.play
                .animations
                .frame(owner, &model)
                .unwrap()
                .pose
                .local()[usize::from(model.resolve_joint_name("root").unwrap())]
            .translation
            .x - 0.1)
                .abs()
                < 1e-6
        );
    }
    app.toggle_play().unwrap();
    assert_eq!(app.play.animations.owner_count(), 0);
    assert_eq!(app.authoring_document().unwrap(), authored);
    app.stop_workers().unwrap();
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn production_play_dispatches_moving_fade_and_preserves_late_failure() {
    let directory = std::env::temp_dir().join(format!(
        "voxy-production-fade-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    let original = gltf::binary::Glb::from_slice(include_bytes!(
        "../../../voxy_render/examples/assets/animated-triangle.glb"
    ))
    .unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&original.json).unwrap();
    json["animations"][0]["name"] = "walk".into();
    let mut bin = original.bin.as_ref().unwrap().to_vec();
    let mut append = |values: &[f32], kind: &str| {
        let offset = bin.len();
        for value in values {
            bin.extend(value.to_le_bytes());
        }
        let view = json["bufferViews"].as_array().unwrap().len();
        json["bufferViews"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "buffer":0,"byteOffset":offset,"byteLength":bin.len()-offset
            }));
        let accessor = json["accessors"].as_array().unwrap().len();
        json["accessors"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "bufferView":view,"componentType":5126,"count":2,"type":kind
            }));
        accessor
    };
    let target_translation = append(&[0., 0., 0., 4., 0., 0.], "VEC3");
    let source_rotation = append(
        &[
            glam::Quat::IDENTITY.to_array(),
            glam::Quat::from_rotation_y(0.25).to_array(),
        ]
        .concat(),
        "VEC4",
    );
    let target_rotation = append(
        &[
            glam::Quat::IDENTITY.to_array(),
            glam::Quat::from_rotation_y(0.5).to_array(),
        ]
        .concat(),
        "VEC4",
    );
    json["buffers"][0]["byteLength"] = bin.len().into();
    json["animations"][0]["samplers"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "input":4,"output":source_rotation,"interpolation":"LINEAR"
        }));
    json["animations"][0]["channels"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "sampler":1,"target":{"node":0,"path":"rotation"}
        }));
    let mut second = json["animations"][0].clone();
    second["name"] = "run".into();
    second["samplers"][0]["output"] = target_translation.into();
    second["samplers"][1]["output"] = target_rotation.into();
    json["animations"].as_array_mut().unwrap().push(second);
    let bytes = gltf::binary::Glb {
        header: original.header,
        json: serde_json::to_vec(&json).unwrap().into(),
        bin: Some(bin.into()),
    }
    .to_vec()
    .unwrap();
    let source = directory.join("moving.glb");
    std::fs::write(&source, bytes).unwrap();
    let mut app = crate::App::new(&source, false).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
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
    app.scene
        .insert_component(
            owner,
            voxy_gameplay::CharacterBody {
                half_extents: [0.125; 3],
                speed: 0.,
                gravity: 0.,
                jump_speed: 0.,
            },
        )
        .unwrap();
    app.scene
        .insert_component(
            owner,
            ModelAnimation {
                root_motion_rotation: true,
                root_motion_axes: [true, false, false],
                ..Default::default()
            },
        )
        .unwrap();
    app.scene
        .insert_component(app.instances[1], ModelAnimation::default())
        .unwrap();
    app.commit_authoring().unwrap();
    let authoring = app.authoring_document().unwrap();
    app.toggle_play().unwrap();
    let owner = app.instances[0];
    let late = app.instances[1];
    let dt = 1. / 60.;
    app.advance_game(dt).unwrap();
    assert!(app.play.animations.has_root_reference(owner));
    let model = app
        .catalog
        .snapshot(app.id.as_ref().expect("model-only fixture"))
        .unwrap()
        .value()
        .animated
        .as_ref()
        .unwrap()
        .clone();
    let frame = app.play.animations.frame(owner, &model).unwrap();
    let before = app.scene.local(owner).unwrap();
    let phase = app.play.animations.clip_phase(owner).unwrap();
    assert_eq!(phase, dt);
    let late_phase = app.play.animations.clip_phase(late).unwrap();
    let serial = app.play.animations.serial();
    let settings = app
        .scene
        .component_mut::<ModelAnimation>(owner)
        .unwrap()
        .unwrap();
    settings.clip = Some(1);
    settings.transition_seconds = 0.125;
    app.scene
        .component_mut::<ModelAnimation>(late)
        .unwrap()
        .unwrap()
        .clip = Some(999);
    app.play
        .player_input
        .event(voxy_gameplay::JUMP, 1.)
        .unwrap();
    assert!(app.advance_game(dt).is_err());
    assert_eq!(app.scene.local(owner).unwrap(), before);
    assert_eq!(app.play.animations.clip_phase(owner).unwrap(), phase);
    assert_eq!(app.play.animations.clip_phase(late).unwrap(), late_phase);
    assert_eq!(app.play.animations.serial(), serial);
    assert!(Arc::ptr_eq(
        &frame,
        &app.play.animations.frame(owner, &model).unwrap()
    ));
    assert!(app.play.player_input.state("jump").unwrap().pressed);
    app.scene
        .component_mut::<ModelAnimation>(late)
        .unwrap()
        .unwrap()
        .clip = Some(0);
    app.advance_game(dt).unwrap();
    assert_eq!(app.play.animations.settings(owner).unwrap().clip, Some(1));
    assert!(app.play.animations.is_transitioning(owner).unwrap());
    assert_eq!(app.play.animations.clip_phase(owner).unwrap(), dt);

    assert!(app.scene.local(owner).unwrap().translation.x > before.translation.x);
    assert!(!app.play.player_input.state("jump").unwrap().pressed);
    for _ in 0..12 {
        app.advance_game(dt).unwrap();
    }
    assert!(!app.play.animations.is_transitioning(owner).unwrap());
    assert_eq!(app.play.animations.serial(), serial + 13);
    let expected_target = (0..13).fold(0_f64, |phase, _| phase + dt);
    let expected_ordinary = (0..14).fold(0_f64, |phase, _| phase + dt);
    assert_eq!(
        app.play.animations.clip_phase(owner).unwrap(),
        expected_target
    );
    assert_eq!(
        app.play.animations.clip_phase(late).unwrap(),
        expected_ordinary
    );
    assert_eq!(
        app.play
            .animations
            .frame(owner, &model)
            .unwrap()
            .pose
            .local()[0]
            .translation,
        Vec3::ZERO
    );
    println!(
        "PRODUCTION_FADE_DISPATCH {:?}",
        (
            app.play.animations.serial(),
            app.play.animations.clip_phase(owner).unwrap(),
            app.scene.local(owner).unwrap().translation.to_array()
        )
    );
    app.toggle_play().unwrap();
    assert_eq!(app.authoring_document().unwrap(), authoring);
    drop(app);
    std::fs::remove_dir_all(directory).unwrap();
}
