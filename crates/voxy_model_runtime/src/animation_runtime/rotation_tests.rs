use super::*;
use glam::{DQuat, Quat, Vec3};
use voxy_gameplay::{BoxCollider, CharacterBody, CharacterPhysics, PhysicsError};
fn model() -> Arc<ModelAsset> {
    Arc::new(
        ModelAsset::parse(
            include_bytes!("../../../voxy_render/examples/assets/root-pivot-turn.glb"),
            &[],
            voxy_model::ModelLimits::default(),
        )
        .unwrap(),
    )
}
pub(super) fn scene_fixture() -> (
    SceneGraph,
    NodeId,
    Arc<ModelAsset>,
    BTreeMap<AssetId, Arc<ModelAsset>>,
) {
    let model = model();
    let mut scene = SceneGraph::new(8);
    let owner = scene.spawn(None, Default::default()).unwrap();
    let asset = AssetId("turn".into());
    scene
        .insert_component(
            owner,
            ModelInstance {
                asset: asset.clone(),
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            ModelAnimation {
                root_motion_rotation: true,
                root_motion_bone: "root".into(),
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            CharacterBody {
                half_extents: [0.4, 0.1, 0.02],
                speed: 0.,
                gravity: 0.,
                ..Default::default()
            },
        )
        .unwrap();
    let wall = scene
        .spawn(
            None,
            voxy_scene::Transform {
                translation: Vec3::Z * 0.25,
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            wall,
            BoxCollider {
                half_extents: [2., 2., 0.02],
            },
        )
        .unwrap();
    (
        scene,
        owner,
        model.clone(),
        BTreeMap::from([(asset, model)]),
    )
}
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn prepared_rotation_and_translation_only_owners_publish_one_atomic_tick() {
    let (mut scene, owner, model, mut models) = scene_fixture();
    let walking = Arc::new(
        ModelAsset::parse(
            include_bytes!("../../../voxy_render/examples/assets/animated-triangle.glb"),
            &[],
            voxy_model::ModelLimits::default(),
        )
        .unwrap(),
    );
    let walk = scene
        .spawn(
            None,
            voxy_scene::Transform {
                translation: Vec3::X * 10.,
                ..Default::default()
            },
        )
        .unwrap();
    let id = AssetId("walk".into());
    scene
        .insert_component(walk, ModelInstance { asset: id.clone() })
        .unwrap();
    scene
        .insert_component(
            walk,
            ModelAnimation {
                root_motion_axes: [true, false, false],
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            walk,
            CharacterBody {
                speed: 0.,
                gravity: 0.,
                ..Default::default()
            },
        )
        .unwrap();
    models.insert(id, walking);
    let runtime = AnimationRuntime::default();
    let candidate = runtime.prepare(&scene, &models, 1. / 60.).unwrap();
    let paths = candidate.trajectories();
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].origin, Vec3::ZERO);
    assert_eq!(paths[0].scale, 1.);
    assert_eq!(
        candidate.frame(owner, &model).unwrap().pose,
        model.skeleton.bind_pose()
    );
    let before = [scene.local(owner).unwrap(), scene.local(walk).unwrap()];
    let mut input = voxy_gameplay::player_input().unwrap();
    input.event(voxy_gameplay::JUMP, 1.).unwrap();
    let mut limited = CharacterPhysics::new(&scene, 2, 1)
        .with_angular_trajectory_query_budget(1)
        .unwrap();
    assert_eq!(
        limited
            .fixed_step_with_motion_and_rigid_trajectories(
                &mut scene,
                &mut input,
                1. / 60.,
                candidate.motions(),
                &paths
            )
            .unwrap_err(),
        PhysicsError::SweepBudget
    );
    assert_eq!(runtime.serial(), 0);
    assert!(runtime.frame(owner, &model).is_none());
    assert!(input.state("jump").unwrap().pressed);
    assert_eq!(scene.local(owner).unwrap(), before[0]);
    assert_eq!(scene.local(walk).unwrap(), before[1]);
    let mut physics = CharacterPhysics::new(&scene, 2, 1);
    let receipt = physics
        .fixed_step_with_motion_and_rigid_trajectories(
            &mut scene,
            &mut input,
            1. / 60.,
            candidate.motions(),
            &paths,
        )
        .unwrap()[0];
    assert!(!receipt.complete);
    assert!((scene.local(walk).unwrap().translation.x - (10. + 2. / 60.)).abs() < 1e-6);
    assert!(!input.state("jump").unwrap().pressed);
    let mut runtime = candidate;
    for _ in 0..11 {
        let next = runtime.prepare(&scene, &models, 1. / 60.).unwrap();
        physics
            .fixed_step_with_motion_and_rigid_trajectories(
                &mut scene,
                &mut input,
                1. / 60.,
                next.motions(),
                &next.trajectories(),
            )
            .unwrap();
        runtime = next;
    }
    let angle = (0.23 / 1_f64.hypot(0.02)).asin() - 0.02_f64.atan2(1.);
    assert!(
        scene
            .local(owner)
            .unwrap()
            .rotation
            .abs_diff_eq(Quat::from_rotation_y(angle as f32), 1e-6)
    );
    assert_eq!(runtime.serial(), 12);
    assert_eq!(
        runtime.frame(owner, &model).unwrap().pose,
        model.skeleton.bind_pose()
    );
    let conflicts = [(owner, Vec3::X)];
    let pose = scene.local(owner).unwrap();
    assert_eq!(
        physics
            .fixed_step_with_motion_and_rigid_trajectories(
                &mut scene,
                &mut input,
                1. / 60.,
                &conflicts,
                &runtime.trajectories()
            )
            .unwrap_err(),
        PhysicsError::InvalidMotion
    );
    assert_eq!(scene.local(owner).unwrap(), pose);
}
#[test]
fn old_authored_settings_default_rotation_off() {
    let settings: ModelAnimation =
        serde_json::from_str(r#"{"clip":0,"speed":1,"root_motion_axes":[true,false,false]}"#)
            .unwrap();
    assert!(!settings.root_motion_rotation);
    let mut value = serde_json::to_value(settings).unwrap();
    value["root_motion_rotation"] = serde_json::json!(true);
    assert!(
        serde_json::from_value::<ModelAnimation>(value)
            .unwrap()
            .root_motion_rotation
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn signed_uniform_parent_converts_composed_motion_and_unproved_ancestors_reject() {
    use voxy_animation::{
        AnimationClip, Interpolation, Joint, JointTangents, JointTrack, Playback, QuatKey,
        Skeleton, TrackInterpolation, Transform, Vec3Key,
    };
    let base = model();
    let build = |scale: Vec3, moving: bool, moving_parent: bool| {
        let mut asset = (*base).clone();
        let parent = Transform {
            translation: Vec3::new(1., 2., 0.),
            rotation: Quat::from_rotation_z(0.3),
            scale,
        };
        asset.skeleton = Skeleton::new(vec![
            Joint {
                name: Arc::from("basis"),
                parent: None,
                bind_local: parent,
                inverse_bind: glam::Mat4::IDENTITY,
            },
            Joint {
                name: Arc::from("root"),
                parent: Some(0),
                bind_local: Transform {
                    translation: Vec3::X * 0.6,
                    ..Transform::IDENTITY
                },
                inverse_bind: glam::Mat4::IDENTITY,
            },
        ])
        .unwrap();
        let mut tracks = vec![JointTrack::default(); 2];
        tracks[1].rotations = vec![
            QuatKey {
                time: 0.,
                value: Quat::IDENTITY,
            },
            QuatKey {
                time: 1.,
                value: Quat::from_rotation_y(1.),
            },
        ];
        if moving_parent {
            tracks[0].translations = vec![
                Vec3Key {
                    time: 0.,
                    value: parent.translation,
                },
                Vec3Key {
                    time: 1.,
                    value: parent.translation + Vec3::Y,
                },
            ];
        }
        let mut modes = vec![TrackInterpolation::default(); 2];
        let mut tangents = vec![JointTangents::default(); 2];
        if moving {
            // Equal translation endpoints do not prove a fixed pivot.
            tracks[1].translations = vec![
                Vec3Key {
                    time: 0.,
                    value: Vec3::X * 0.6,
                },
                Vec3Key {
                    time: 1.,
                    value: Vec3::X * 0.6,
                },
            ];
            modes[1].translation = Interpolation::CubicSpline;
            tangents[1].translation = vec![[Vec3::ZERO, Vec3::Z], [-Vec3::Z, Vec3::ZERO]];
        }
        asset.animations = vec![Arc::new(
            AnimationClip::new_with_tangents(
                "turn",
                1.,
                Playback::Clamp,
                tracks,
                modes,
                tangents,
                &asset.skeleton,
            )
            .unwrap(),
        )];
        Arc::new(asset)
    };
    let model = build(Vec3::new(-2., 2., 2.), false, false);
    let mut scene = SceneGraph::new(2);
    let owner = scene.spawn(None, Default::default()).unwrap();
    let id = AssetId("turn".into());
    scene
        .insert_component(owner, ModelInstance { asset: id.clone() })
        .unwrap();
    scene
        .insert_component(
            owner,
            ModelAnimation {
                root_motion_rotation: true,
                root_motion_joint: 1,
                ..Default::default()
            },
        )
        .unwrap();
    scene
        .insert_component(
            owner,
            CharacterBody {
                speed: 0.,
                gravity: 0.,
                ..Default::default()
            },
        )
        .unwrap();
    let runtime = AnimationRuntime::default();
    let models = BTreeMap::from([(id.clone(), model.clone())]);
    let prepared = runtime.prepare(&scene, &models, 0.1).unwrap();
    let paths = prepared.trajectories();
    let parent = model.skeleton.joints()[0].bind_local;
    assert!(paths[0].origin.abs_diff_eq(parent.translation, 1e-6));
    let expected_axis = DQuat::from_rotation_z(0.3) * -glam::DVec3::Y;
    let delta =
        paths[0].basis * paths[0].trajectory.end_transform().rotation * paths[0].basis.conjugate();
    assert!(delta.abs_diff_eq(
        DQuat::from_axis_angle(expected_axis, f64::from(0.1_f32)),
        1e-7
    ));
    let frame = prepared.frame(owner, &model).unwrap();
    assert_eq!(frame.pose.local()[1].rotation, Quat::IDENTITY);
    for (scale, moving, moving_parent, message) in [
        (Vec3::new(-2., 3., 2.), false, false, "nonuniform scale"),
        (Vec3::new(-2., 2., 2.), false, true, "parent is moving"),
    ] {
        let unsupported = build(scale, moving, moving_parent);
        assert!(
            prepared
                .prepare(&scene, &BTreeMap::from([(id.clone(), unsupported)]), 0.1)
                .unwrap_err()
                .to_string()
                .contains(message)
        );
        assert_eq!(prepared.serial(), 1);
        assert!(Arc::ptr_eq(&frame, &prepared.frame(owner, &model).unwrap()));
    }
    for (scale, axes) in [
        (Vec3::new(-2., 2., 2.), [false; 3]),
        (Vec3::new(-2., 2., 2.), [true; 3]),
        (Vec3::splat(0.5), [false, false, true]),
    ] {
        let moving = build(scale, true, false);
        scene.set_local(owner, Default::default()).unwrap();
        scene
            .component_mut::<ModelAnimation>(owner)
            .unwrap()
            .unwrap()
            .root_motion_axes = axes;
        let candidate = runtime
            .prepare(&scene, &BTreeMap::from([(id.clone(), moving.clone())]), 0.1)
            .unwrap();
        assert!(candidate.motions().is_empty());
        let paths = candidate.trajectories();
        assert_eq!(paths.len(), 1);
        let t = f64::from(0.1_f32);
        let source_rotation = DQuat::from_rotation_y(t);
        let source_position = glam::DVec3::X * f64::from(0.6_f32) + glam::DVec3::Z * (t * (1. - t));
        let pivot = if axes[2] {
            glam::DVec3::X * f64::from(0.6_f32)
        } else {
            source_position
        };
        let source_translation = source_position - source_rotation * pivot;
        let delta = paths[0].basis * source_rotation * paths[0].basis.conjugate();
        let expected = paths[0].scale * (paths[0].basis * source_translation)
            + paths[0].origin.as_dvec3()
            - delta * paths[0].origin.as_dvec3();
        let frame = candidate.frame(owner, &moving).unwrap();
        assert_eq!(frame.pose.local()[1].rotation, Quat::IDENTITY);
        let expected_bone = if axes[2] {
            Vec3::X * 0.6
        } else {
            source_position.as_vec3()
        };
        assert!(
            frame.pose.local()[1]
                .translation
                .abs_diff_eq(expected_bone, 1e-7)
        );
        let mut physics = CharacterPhysics::new(&scene, 1, 0);
        let mut input = voxy_gameplay::player_input().unwrap();
        let receipt = physics
            .fixed_step_with_motion_and_rigid_trajectories(
                &mut scene,
                &mut input,
                0.1,
                candidate.motions(),
                &paths,
            )
            .unwrap()[0];
        assert!(receipt.complete);
        assert!(
            receipt.displacement.as_dvec3().abs_diff_eq(expected, 2e-7),
            "{receipt:?} {expected:?}"
        );
        assert!(receipt.rotation.abs_diff_eq(delta, 1e-7));
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
fn retargeted_pivot_turn_uses_target_origin_and_collision_acceptance() {
    let (mut scene, owner, source, _) = scene_fixture();
    let glb = gltf::binary::Glb::from_slice(include_bytes!(
        "../../../voxy_render/examples/assets/root-pivot-turn.glb"
    ))
    .unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&glb.json).unwrap();
    json["nodes"][0]["name"] = serde_json::json!("targetRoot");
    json["nodes"][0]["translation"] = serde_json::json!([0.8, 0., 0.]);
    json["animations"] = serde_json::json!([]);
    let bytes = gltf::binary::Glb {
        header: glb.header,
        json: serde_json::to_vec(&json).unwrap().into(),
        bin: glb.bin,
    }
    .to_vec()
    .unwrap();
    let target =
        Arc::new(ModelAsset::parse(&bytes, &[], voxy_model::ModelLimits::default()).unwrap());
    let models = BTreeMap::from([
        (AssetId("turn".into()), target.clone()),
        (AssetId("source".into()), source),
    ]);
    scene
        .insert_component(
            owner,
            crate::ModelRetarget {
                source: "source".into(),
                joints: vec![crate::RetargetJointProfile {
                    source: "root".into(),
                    target: "targetRoot".into(),
                    rotation_basis: Quat::IDENTITY.to_array(),
                    translation_basis: Quat::IDENTITY.to_array(),
                    translation_scale: 2.,
                }],
                morphs: Vec::new(),
            },
        )
        .unwrap();
    scene
        .component_mut::<ModelAnimation>(owner)
        .unwrap()
        .unwrap()
        .root_motion_axes = [true, false, true];
    let runtime = AnimationRuntime::default();
    let candidate = runtime.prepare(&scene, &models, 1. / 60.).unwrap();
    let span = candidate.trajectories()[0].trajectory.spans()[0].clone();
    let end = span.sample(1.).unwrap();
    let angle = 2. * (8_f64 * (1. / 60.) * (1. - 1. / 60.)).atan();
    assert!(
        (end.rotation * glam::DVec3::X)
            .abs_diff_eq(DQuat::from_rotation_y(angle) * glam::DVec3::X, 1e-7)
    );
    assert!(end.translation.abs_diff_eq(
        glam::DVec3::new(0.8 * (1. - angle.cos()), 0., 0.8 * angle.sin()),
        1e-7
    ));
    let before = scene.local(owner).unwrap();
    let mut input = voxy_gameplay::player_input().unwrap();
    let mut exhausted = CharacterPhysics::new(&scene, 1, 1)
        .with_angular_trajectory_query_budget(1)
        .unwrap();
    assert!(
        exhausted
            .fixed_step_with_motion_and_rigid_trajectories(
                &mut scene,
                &mut input,
                1. / 60.,
                candidate.motions(),
                &candidate.trajectories()
            )
            .is_err()
    );
    assert_eq!(scene.local(owner).unwrap(), before);
    assert_eq!(runtime.serial(), 0);
    let mut physics = CharacterPhysics::new(&scene, 1, 1);
    let mut accepted = runtime;
    for _ in 0..12 {
        let next = accepted.prepare(&scene, &models, 1. / 60.).unwrap();
        physics
            .fixed_step_with_motion_and_rigid_trajectories(
                &mut scene,
                &mut input,
                1. / 60.,
                next.motions(),
                &next.trajectories(),
            )
            .unwrap();
        accepted = next;
    }
    let contact = (0.23 / 1.2_f64.hypot(0.02)).asin() - 0.02_f64.atan2(1.2);
    let actor = scene.local(owner).unwrap();
    assert!(
        actor
            .rotation
            .abs_diff_eq(Quat::from_rotation_y(contact as f32), 1e-6)
    );
    assert!(actor.translation.abs_diff_eq(
        Vec3::new(
            (0.8 * (1. - contact.cos())) as f32,
            0.,
            (0.8 * contact.sin()) as f32
        ),
        1e-6
    ));
    assert_eq!(
        accepted.frame(owner, &target).unwrap().pose,
        target.skeleton.bind_pose()
    );
    let frame = accepted.frame(owner, &target).unwrap();
    scene
        .component_mut::<crate::ModelRetarget>(owner)
        .unwrap()
        .unwrap()
        .joints[0]
        .translation_basis = Quat::from_rotation_z(0.3).to_array();
    assert!(accepted.prepare(&scene, &models, 1. / 60.).is_err());
    assert!(Arc::ptr_eq(
        &frame,
        &accepted.frame(owner, &target).unwrap()
    ));
    assert_eq!(accepted.serial(), 12);
}

#[test]
fn paused_angular_fade_runs_through_owner_and_physics_without_actor_drift() {
    let (mut scene, owner, original, _) = scene_fixture();
    let mut asset = (*original).clone();
    asset.animations.push(asset.animations[0].clone());
    let model = Arc::new(asset);
    let models = BTreeMap::from([(AssetId("turn".into()), model.clone())]);
    let mut runtime = AnimationRuntime::default()
        .prepare(&scene, &models, 0.025)
        .unwrap();
    {
        let settings = scene
            .component_mut::<ModelAnimation>(owner)
            .unwrap()
            .unwrap();
        settings.clip = Some(1);
        settings.speed = 0.;
        settings.transition_seconds = 0.1;
    }
    let before = scene.local(owner).unwrap();
    let mut physics = CharacterPhysics::new(&scene, 1, 1);
    let mut input = voxy_gameplay::player_input().unwrap();
    for tick in 1..=4 {
        let candidate = runtime.prepare(&scene, &models, 0.025).unwrap();
        let frame = candidate.frame(owner, &model).unwrap();
        assert!((frame.transition_weight - tick as f32 * 0.25).abs() < 1e-6);
        assert_eq!(candidate.clip_phase(owner).unwrap(), 0.);
        for trajectory in candidate.trajectories() {
            assert!(trajectory.trajectory.spans().is_empty());
        }
        physics
            .fixed_step_with_motion_and_rigid_trajectories(
                &mut scene,
                &mut input,
                0.025,
                candidate.motions(),
                &candidate.trajectories(),
            )
            .unwrap();
        assert_eq!(scene.local(owner).unwrap(), before);
        runtime = candidate;
        if tick == 1 {
            scene
                .component_mut::<ModelAnimation>(owner)
                .unwrap()
                .unwrap()
                .speed = 1.;
            assert!(runtime.prepare(&scene, &models, 0.025).is_err());
            assert!(Arc::ptr_eq(&frame, &runtime.frame(owner, &model).unwrap()));
            assert_eq!(scene.local(owner).unwrap(), before);
            scene
                .component_mut::<ModelAnimation>(owner)
                .unwrap()
                .unwrap()
                .speed = 0.;
        }
    }
    scene
        .component_mut::<ModelAnimation>(owner)
        .unwrap()
        .unwrap()
        .speed = 1.;
    let resumed = runtime.prepare(&scene, &models, 0.025).unwrap();
    assert!((resumed.clip_phase(owner).unwrap() - 0.025).abs() < 1e-6);
    assert!(
        resumed
            .trajectories()
            .iter()
            .any(|trajectory| !trajectory.trajectory.spans().is_empty())
    );
}

// Distinct target and source revisions make it impossible to accidentally
// skin the source or resolve its clips on the target by index.
fn mapped_fade_fixture() -> (
    SceneGraph,
    NodeId,
    Arc<ModelAsset>,
    BTreeMap<AssetId, Arc<ModelAsset>>,
) {
    use voxy_animation::{AnimationClip, JointTrack, Playback, QuatKey, Vec3Key};
    let (mut scene, owner, original, _) = scene_fixture();
    let mut target = (*original).clone();
    target.animations.clear();
    let target = Arc::new(target);
    let mut source = (*original).clone();
    source.animations = ["walk", "run"]
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mut tracks = vec![JointTrack::default(); source.skeleton.joints().len()];
            let anchor = source.skeleton.joints()[0].bind_local.translation;
            tracks[0].translations = vec![
                Vec3Key {
                    time: 0.,
                    value: anchor,
                },
                Vec3Key {
                    time: 1.,
                    value: anchor + Vec3::X * (0.05 + 0.02 * i as f32),
                },
            ];
            tracks[0].rotations = vec![
                QuatKey {
                    time: 0.,
                    value: Quat::IDENTITY,
                },
                QuatKey {
                    time: 1.,
                    value: Quat::from_rotation_y(0.1 + i as f32 * 0.1),
                },
            ];
            Arc::new(
                AnimationClip::new(*name, 1., Playback::Loop, tracks, &source.skeleton).unwrap(),
            )
        })
        .collect();
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let basis = [0., -h, 0., h];
    scene
        .insert_component(
            owner,
            crate::ModelRetarget {
                source: "source:rig".into(),
                joints: vec![crate::RetargetJointProfile {
                    source: "root".into(),
                    target: "root".into(),
                    rotation_basis: basis,
                    translation_basis: basis,
                    translation_scale: 2.,
                }],
                morphs: Vec::new(),
            },
        )
        .unwrap();
    let settings = scene
        .component_mut::<ModelAnimation>(owner)
        .unwrap()
        .unwrap();
    settings.root_motion_axes = [false, false, true];
    settings.clip_name = "walk".into();
    let models = BTreeMap::from([
        (AssetId("turn".into()), target.clone()),
        (AssetId("source:rig".into()), Arc::new(source)),
    ]);
    (scene, owner, target, models)
}

#[test]
fn mapped_rigid_fade_uses_source_axes_and_rejects_a_replaced_source() {
    let (mut scene, owner, target, models) = mapped_fade_fixture();
    let mut physics = CharacterPhysics::new(&scene, 1, 1);
    let mut input = voxy_gameplay::player_input().unwrap();
    let dt = 1. / 60.;
    let runtime = AnimationRuntime::default()
        .fixed_step(&mut scene, &models, &mut physics, &mut input, dt)
        .unwrap();
    let before = scene.local(owner).unwrap();
    assert!(before.translation.z > 0.0016);
    let settings = scene
        .component_mut::<ModelAnimation>(owner)
        .unwrap()
        .unwrap();
    settings.clip_name = "run".into();
    settings.transition_seconds = 0.25;
    settings.events = vec![crate::ModelAnimationEvent {
        name: "foot".into(),
        phase: 0.04,
    }];
    let (_, plans) = runtime
        .prepare_scene_fades(&scene, &models, dt, 1e-4, 1e-4, 4096)
        .unwrap();
    assert_eq!(plans.len(), 1);
    let mut replaced = models.clone();
    let source = AssetId("source:rig".into());
    replaced.insert(source.clone(), Arc::new((*models[&source]).clone()));
    assert!(plans[0].admit_scene(&scene, &replaced).is_err());
    assert_eq!(scene.local(owner).unwrap(), before);
    let mut accepted = runtime;
    let mut markers = Vec::new();
    for tick in 1..=16 {
        accepted = accepted
            .fixed_step(&mut scene, &models, &mut physics, &mut input, dt)
            .unwrap();
        markers.extend(accepted.take_events());
        let frame = accepted.frame(owner, &target).unwrap();
        assert_eq!(frame.pose, target.skeleton.bind_pose());
        assert_eq!(accepted.is_transitioning(owner), Some(tick < 15));
        if tick == 4 {
            let id = voxy_scene::ObjectId("actor".into());
            let text = accepted
                .capture_portable(
                    &scene,
                    |node| (node == owner).then(|| id.clone()),
                    &models,
                    4 << 20,
                )
                .unwrap()
                .unwrap();
            let load = |text: &str| {
                AnimationRuntime::restore_portable(
                    &scene,
                    |name| (name == &id).then_some(owner),
                    &models,
                    Some(text),
                    4 << 20,
                )
            };
            let mut bad: serde_json::Value = serde_json::from_str(&text).unwrap();
            bad["owners"][0]["animation_model"] = "turn".into();
            assert!(load(&bad.to_string()).is_err());
            let restored = load(&text).unwrap();
            assert_eq!(restored.clip_phase(owner), accepted.clip_phase(owner));
            assert_eq!(restored.frame(owner, &target).unwrap().pose, frame.pose);
            assert_eq!(
                restored
                    .capture_portable(&scene, |_| Some(id.clone()), &models, 4 << 20)
                    .unwrap()
                    .as_deref(),
                Some(text.as_str())
            );
            accepted = restored;
        }
    }
    assert_eq!(markers.len(), 1);
    assert_eq!(&*markers[0].1.name, "foot");
    assert_eq!(accepted.clip_name(owner), Some("run"));
    // A Z axis request on the source directly would lose the full 3 cm stride.
    let pose = scene.local(owner).unwrap();
    assert!(pose.translation.z > before.translation.z + 0.03, "{pose:?}");
    assert!(pose.rotation.y > before.rotation.y);
}
