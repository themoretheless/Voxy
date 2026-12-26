//! Test-only CPU reference for the former per-draw sampler. Keep its
//! endpoint, extraction and loop cases as a differential oracle. The game
//! renderer has no clock, event dispatch, or authority to move a body.
use super::*;
use glam::{DQuat, Mat4, Quat};
use voxy_model::ModelAnimation;

#[derive(Clone, Copy)]
struct RootClock {
    clip: usize,
    joint: u16,
    time: f64,
    speed: f32,
}

fn root_motion_step(
    clock: &mut Option<RootClock>,
    graph: &voxy_scene::SceneGraph,
    owner: NodeId,
    asset: &ModelAsset,
    time: f32,
) -> Option<(Vec3, Quat)> {
    // Inactive owners and invalid bindings discard their baseline. Reactivation
    // establishes a fresh clock instead of consuming the hidden interval.
    let previous = clock.take();
    if !graph.active_in_hierarchy(owner).ok()? {
        return None;
    }
    let animation = graph.component::<ModelAnimation>(owner).ok()??;
    if !animation.root_motion_rotation && !animation.root_motion_axes.contains(&true) {
        return None;
    }
    let clip = animation_clip_index(asset, animation)?;
    let track = asset.animations.get(clip)?;
    let joint = animation.resolve_motion_joint(asset).ok()?;
    let speed = animation.speed;
    let time = f64::from(time) * f64::from(speed);
    if !time.is_finite() || time < 0. {
        return None;
    }
    *clock = Some(RootClock {
        clip,
        joint,
        time,
        speed,
    });
    let previous = previous?;
    if previous.clip != clip
        || previous.joint != joint
        || previous.speed.to_bits() != speed.to_bits()
        || previous.time >= time
    {
        return None;
    }
    let mut translation = track
        .root_translation_delta(joint, previous.time, time)
        .ok()?;
    for (axis, enabled) in animation.root_motion_axes.into_iter().enumerate() {
        if !enabled {
            translation[axis] = 0.0;
        }
    }
    let rotation = if animation.root_motion_rotation {
        let curve = track.root_rotation_curve(joint).ok()?;
        (curve.sample(time).ok()? * curve.sample(previous.time).ok()?.inverse())
            .as_quat()
            .normalize()
    } else {
        Quat::IDENTITY
    };
    let delta = match voxy_model::constant_parent_basis(asset, animation, joint) {
        Ok(basis) => convert_root_delta(translation, rotation, basis),
        Err(_) => (translation, rotation),
    };
    (delta.0 != Vec3::ZERO || delta.1 != Quat::IDENTITY).then_some(delta)
}

fn sample_animation_frame(
    asset: &ModelAsset,
    animation: &ModelAnimation,
    clip: Option<usize>,
    time: f32,
) -> Result<voxy_animation::AnimatorFrame, String> {
    let extract = clip.is_some()
        && (animation.root_motion_rotation || animation.root_motion_axes.contains(&true));
    if extract || !animation.morph_weights.is_empty() {
        let phase = clip
            .and_then(|index| asset.animations.get(index))
            .map_or(0.0, |clip| {
                (f64::from(time) / f64::from(clip.duration())).rem_euclid(1.0)
            });
        let mut frame = asset
            .sample_frame_phase(clip, phase)
            .map_err(|error| error.to_string())?;
        if extract {
            // The owner already carries these channels. Keep the skin in
            // place through the loop seam, as in editor playback.
            frame.root_motion_joint = animation
                .resolve_motion_joint(asset)
                .map_err(|e| e.to_string())?;
            frame = frame
                .into_in_place_translation(&asset.skeleton, animation.root_motion_axes)
                .map_err(|e| e.to_string())?
                .0;
            if animation.root_motion_rotation {
                frame = frame
                    .without_root_rotation(&asset.skeleton)
                    .map_err(|e| e.to_string())?;
            }
        }
        animation
            .apply_morph_weights(asset, &mut frame)
            .map_err(|error| error.to_string())?;
        return Ok(frame);
    }
    asset
        .sample_frame_time(clip, time)
        .map_err(|error| error.to_string())
}

fn sample_animation_meshes(
    asset: &ModelAsset,
    animation: &ModelAnimation,
    clip: Option<usize>,
    time: f32,
) -> Result<Vec<SceneMesh>, String> {
    let frame = sample_animation_frame(asset, animation, clip, time)?;
    asset
        .scene_meshes_frame(&frame)
        .map_err(|error| error.to_string())
}

enum Sample {
    Pose(Arc<voxy_animation::AnimatorFrame>),
    // Existing clip switches interpolate final positions and normals in mesh
    // space. Graph transitions already blend the pose before skinning.
    MeshFade(Vec<SceneMesh>),
}

fn blend_meshes(from: &[SceneMesh], to: &[SceneMesh], alpha: f32) -> Option<Vec<SceneMesh>> {
    if from.len() != to.len() {
        return None;
    }
    from.iter()
        .zip(to)
        .map(|(from, to)| {
            if from.vertices().len() != to.vertices().len() || from.indices() != to.indices() {
                return None;
            }
            let vertices = from
                .vertices()
                .iter()
                .zip(to.vertices())
                .map(|(from, to)| voxy_render::SceneVertex {
                    position: [
                        from.position[0] + (to.position[0] - from.position[0]) * alpha,
                        from.position[1] + (to.position[1] - from.position[1]) * alpha,
                        from.position[2] + (to.position[2] - from.position[2]) * alpha,
                    ],
                    uv: from.uv,
                    color: from.color,
                })
                .collect();
            let mut mesh = SceneMesh::new(vertices, from.indices().to_vec()).ok()?;
            if let (Some(from_normals), Some(to_normals)) =
                (from.authored_normals(), to.authored_normals())
            {
                let normals = from_normals
                    .iter()
                    .zip(to_normals)
                    .map(|(from, to)| {
                        [
                            from[0] + (to[0] - from[0]) * alpha,
                            from[1] + (to[1] - from[1]) * alpha,
                            from[2] + (to[2] - from[2]) * alpha,
                        ]
                    })
                    .collect();
                mesh = mesh.with_normals(normals).ok()?;
            }
            Some(mesh)
        })
        .collect()
}

#[derive(Clone, Default)]
struct ClipTransition {
    current: Option<usize>,
    previous: Option<(usize, f32)>,
}

impl ClipTransition {
    fn sample(
        &mut self,
        asset: &ModelAsset,
        animation: &ModelAnimation,
        clip: Option<usize>,
        time: f32,
    ) -> Result<Sample, String> {
        if self.current != clip {
            self.previous = self.current.map(|index| (index, time));
            self.current = clip;
        }
        let current = sample_animation_frame(asset, animation, clip, time)?;
        if let Some((previous_clip, started)) = self.previous {
            let duration = animation.transition_seconds;
            if duration.is_finite() && duration > 0. && time >= started && time - started < duration
            {
                let alpha = (time - started) / duration;
                let previous =
                    sample_animation_meshes(asset, animation, Some(previous_clip), time)?;
                let target = asset
                    .scene_meshes_frame(&current)
                    .map_err(|e| e.to_string())?;
                let meshes = blend_meshes(&previous, &target, alpha)
                    .ok_or("incompatible mesh transition")?;
                return Ok(Sample::MeshFade(meshes));
            }
            self.previous = None;
        }
        Ok(Sample::Pose(Arc::new(current)))
    }
}

fn convert_root_delta(
    translation: Vec3,
    rotation: Quat,
    basis: (Mat4, DQuat, f64),
) -> (Vec3, Quat) {
    let (matrix, parent_rotation, scale) = basis;
    let scale = scale as f32;
    let translation = matrix.transform_vector3(translation) * scale;
    let parent_rotation = Quat::from_xyzw(
        parent_rotation.x as f32,
        parent_rotation.y as f32,
        parent_rotation.z as f32,
        parent_rotation.w as f32,
    )
    .normalize();
    let rotation = (parent_rotation * rotation * parent_rotation.inverse()).normalize();
    (translation, rotation)
}

fn phase_crossed(previous: Option<f64>, current: f64, event: f64) -> bool {
    match previous {
        Some(previous) if current >= previous => event > previous && event <= current,
        Some(previous) => event > previous || event <= current,
        None => event > 0.0 && event <= current,
    }
}

fn animation_clip_index(asset: &ModelAsset, animation: &ModelAnimation) -> Option<usize> {
    if !animation.clip_name.is_empty()
        && let Some(index) = asset
            .animations
            .iter()
            .position(|clip| clip.name() == animation.clip_name)
    {
        return Some(index);
    }
    animation.clip
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_animation::{AnimationClip, JointTrack, Playback, QuatKey, Vec3Key};
    use voxy_model::ModelLimits;

    #[test]
    fn named_animation_clip_resolves_before_numeric_fallback() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/fox/Fox.glb");
        let raw = std::fs::read(path).unwrap();
        let asset = ModelAsset::parse_animated(
            &raw,
            &[],
            ModelLimits {
                bytes: 32 * 1024 * 1024,
                vertices: 65_536,
                indices: 196_608,
                keys: 65_536,
            },
        )
        .unwrap();
        let name = asset.animations[0].name().to_owned();
        let named = ModelAnimation {
            clip_name: name,
            clip: Some(asset.animations.len().saturating_sub(1)),
            ..Default::default()
        };
        assert_eq!(animation_clip_index(&asset, &named), Some(0));
        let numeric = ModelAnimation {
            clip_name: "missing-clip".into(),
            clip: Some(0),
            ..Default::default()
        };
        assert_eq!(animation_clip_index(&asset, &numeric), Some(0));
    }

    #[test]
    fn animation_phase_crossing_handles_loops() {
        assert!(phase_crossed(Some(0.1), 0.3, 0.2));
        assert!(!phase_crossed(Some(0.1), 0.3, 0.4));
        assert!(phase_crossed(Some(0.9), 0.1, 0.0));
        assert!(phase_crossed(Some(0.9), 0.1, 0.95));
        assert!(!phase_crossed(Some(0.9), 0.1, 0.5));
        assert!(phase_crossed(None, 0.3, 0.2));
        assert!(!phase_crossed(None, 0.3, 0.0));
    }
    fn walking_asset() -> ModelAsset {
        let raw = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../voxy_render/examples/assets/fox/Fox.glb"),
        )
        .unwrap();
        let mut asset = ModelAsset::parse_animated(&raw, &[], ModelLimits::default()).unwrap();
        let mut tracks = vec![JointTrack::default(); asset.skeleton.joints().len()];
        tracks[0].translations = vec![
            Vec3Key {
                time: 0.,
                value: Vec3::ZERO,
            },
            Vec3Key {
                time: 1.,
                value: Vec3::new(1., 2., 3.),
            },
        ];
        tracks[0].rotations = vec![
            QuatKey {
                time: 0.,
                value: Quat::IDENTITY,
            },
            QuatKey {
                time: 1.,
                value: Quat::from_rotation_y(0.5),
            },
        ];
        asset.animations[0] = Arc::new(
            AnimationClip::new("walk", 1., Playback::Loop, tracks, &asset.skeleton).unwrap(),
        );
        asset
    }

    #[test]
    fn root_motion_delta_respects_axes_and_rotation() {
        let asset = walking_asset();
        let mut graph = voxy_scene::SceneGraph::new(1);
        let owner = graph.spawn(None, voxy_scene::Transform::default()).unwrap();
        let animation = ModelAnimation {
            root_motion_axes: [true, false, false],
            root_motion_rotation: true,
            ..Default::default()
        };
        graph.insert_component(owner, animation).unwrap();
        let mut clock = None;
        let mut step = |time| root_motion_step(&mut clock, &graph, owner, &asset, time);
        assert!(step(0.98).is_none());
        let (delta, rotation) = step(1.02).unwrap();
        assert!(delta.abs_diff_eq(Vec3::X * 0.04, 1e-5));
        assert!(rotation.abs_diff_eq(Quat::from_rotation_y(0.02), 1e-5));
        let (delta, rotation) = step(3.02).unwrap();
        assert!(delta.abs_diff_eq(Vec3::X * 2., 1e-5));
        assert!(rotation.abs_diff_eq(Quat::from_rotation_y(1.), 1e-5));
        assert!(step(0.1).is_none());
    }

    #[test]
    fn accepted_skin_matches_cpu_reference_with_and_without_extraction() {
        use std::collections::BTreeMap;
        use voxy_assets::AssetId;
        use voxy_model_runtime::{AnimationRuntime, ModelInstance};

        let model = Arc::new(walking_asset());
        let asset = AssetId("walk".into());
        let models = BTreeMap::from([(asset.clone(), model.clone())]);
        let mut graph = voxy_scene::SceneGraph::new(1);
        let owner = graph.spawn(None, Default::default()).unwrap();
        graph
            .insert_component(owner, ModelInstance { asset })
            .unwrap();
        graph
            .insert_component(owner, voxy_gameplay::CharacterBody::default())
            .unwrap();
        for extract in [false, true] {
            let settings = ModelAnimation {
                clip: Some(0),
                root_motion_axes: [extract; 3],
                root_motion_rotation: extract,
                ..Default::default()
            };
            graph.insert_component(owner, settings.clone()).unwrap();
            let mut runtime = AnimationRuntime::default();
            for tick in 1..=20 {
                runtime = runtime.prepare(&graph, &models, 1. / 16.).unwrap();
                if !matches!(tick, 1 | 12 | 16 | 20) {
                    continue;
                }
                let pose = runtime.frame(owner, &model).unwrap();
                let actual = model.scene_meshes_frame(&pose).unwrap();
                let expected =
                    sample_animation_meshes(&model, &settings, Some(0), tick as f32 / 16.).unwrap();
                assert!(!expected.is_empty());
                assert_eq!(actual.len(), expected.len());
                for (mesh, reference) in actual.iter().zip(&expected) {
                    assert_eq!(mesh.indices(), reference.indices());
                    assert!(
                        mesh.vertices() == reference.vertices(),
                        "extract={extract}, tick={tick}"
                    );
                }
            }
        }
    }

    #[test]
    fn displayed_skin_does_not_repeat_extracted_motion() {
        let asset = walking_asset();
        let animation = ModelAnimation {
            root_motion_axes: [true; 3],
            root_motion_rotation: true,
            ..Default::default()
        };
        let bind = asset.sample_meshes(None, 0.).unwrap();
        let meshes = sample_animation_meshes(&asset, &animation, Some(0), 0.75).unwrap();
        assert!(!meshes.is_empty());
        assert_eq!(meshes.len(), bind.len());
        for (mesh, reference) in meshes.iter().zip(&bind) {
            assert_eq!(mesh.vertices(), reference.vertices());
        }
    }

    #[test]
    fn inactive_parent_discards_root_motion_until_reactivated() {
        let asset = walking_asset();
        let mut graph = voxy_scene::SceneGraph::new(2);
        let parent = graph.spawn(None, voxy_scene::Transform::default()).unwrap();
        let owner = graph
            .spawn(Some(parent), voxy_scene::Transform::default())
            .unwrap();
        graph
            .insert_component(
                owner,
                ModelAnimation {
                    root_motion_axes: [true, false, false],
                    ..Default::default()
                },
            )
            .unwrap();
        let mut clock = None;
        let mut step = |graph: &voxy_scene::SceneGraph, time| {
            root_motion_step(&mut clock, graph, owner, &asset, time)
        };
        assert!(step(&graph, 0.).is_none());
        graph.set_active(parent, false).unwrap();
        assert!(step(&graph, 0.25).is_none());
        graph.set_active(parent, true).unwrap();
        assert!(step(&graph, 0.75).is_none());
        let (delta, rotation) = step(&graph, 1.).unwrap();
        assert!(delta.abs_diff_eq(Vec3::X * 0.25, 1e-5));
        assert_eq!(rotation, Quat::IDENTITY);
    }

    #[test]
    fn root_motion_parent_basis_converts_translation_and_rotation() {
        let basis = (
            Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2),
            DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2),
            2.0,
        );
        let (translation, rotation) =
            convert_root_delta(Vec3::X, Quat::from_rotation_y(0.5), basis);
        assert!((translation - Vec3::new(0.0, 0.0, -2.0)).length() < 1e-5);
        assert!(rotation.angle_between(Quat::from_rotation_y(0.5)) < 1e-4);
    }
    #[test]
    fn morph_capable_sample_path_produces_finite_meshes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/fox/Fox.glb");
        let raw = std::fs::read(path).unwrap();
        let asset = ModelAsset::parse_animated(
            &raw,
            &[],
            ModelLimits {
                bytes: 32 * 1024 * 1024,
                vertices: 65_536,
                indices: 196_608,
                keys: 65_536,
            },
        )
        .unwrap();
        let meshes = asset.sample_meshes(Some(0), 0.5).unwrap();
        assert_eq!(meshes.len(), asset.primitives.len());
        assert!(meshes.iter().all(|mesh| {
            mesh.vertices()
                .iter()
                .all(|vertex| vertex.position.iter().all(|value| value.is_finite()))
        }));
    }
    #[test]
    fn authored_morph_overrides_are_rejected_for_missing_shapes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/fox/Fox.glb");
        let raw = std::fs::read(path).unwrap();
        let asset = ModelAsset::parse_animated(
            &raw,
            &[],
            ModelLimits {
                bytes: 32 * 1024 * 1024,
                vertices: 65_536,
                indices: 196_608,
                keys: 65_536,
            },
        )
        .unwrap();
        let animation = ModelAnimation::default();
        let meshes = sample_animation_meshes(&asset, &animation, Some(0), 0.5).unwrap();
        assert_eq!(meshes.len(), asset.primitives.len());
        let mut overridden = animation;
        overridden
            .morph_weights
            .insert("missing-shape".into(), vec![1.0]);
        assert!(sample_animation_meshes(&asset, &overridden, Some(0), 0.5).is_err());
    }
    #[test]
    fn clip_change_begins_at_the_previous_mesh_and_ends_at_the_target() {
        let model = walking_asset();
        let settings = ModelAnimation {
            transition_seconds: 0.5,
            ..Default::default()
        };
        let mut transition = ClipTransition::default();
        let _ = transition.sample(&model, &settings, Some(0), 0.).unwrap();
        for (time, alpha) in [(0.125, 0.), (0.25, 0.25), (0.5, 0.75)] {
            let Sample::MeshFade(meshes) =
                transition.sample(&model, &settings, Some(1), time).unwrap()
            else {
                panic!("mesh fade should be active");
            };
            let source = model.sample_meshes(Some(0), time).unwrap();
            let target = model.sample_meshes(Some(1), time).unwrap();
            assert_ne!(source[0].vertices(), target[0].vertices());
            assert_eq!(meshes.len(), target.len());
            for ((mesh, from), to) in meshes.iter().zip(&source).zip(&target) {
                for ((actual, a), b) in mesh
                    .vertices()
                    .iter()
                    .zip(from.vertices())
                    .zip(to.vertices())
                {
                    for i in 0..3 {
                        assert_eq!(
                            actual.position[i],
                            a.position[i] + (b.position[i] - a.position[i]) * alpha
                        );
                    }
                }
            }
        }
        let Sample::Pose(frame) = transition
            .sample(&model, &settings, Some(1), 0.625)
            .unwrap()
        else {
            panic!("lingering mesh fade");
        };
        let target = model.sample_meshes(Some(1), 0.625).unwrap();
        assert_eq!(
            model.scene_meshes_frame(&frame).unwrap()[0].vertices(),
            target[0].vertices()
        );
    }

    #[test]
    fn mesh_blend_interpolates_positions() {
        let vertices = |z: f32| {
            vec![
                SceneVertex {
                    position: [0.0, 0.0, z],
                    uv: [0.0; 2],
                    color: [1.0; 4],
                },
                SceneVertex {
                    position: [1.0, 0.0, z],
                    uv: [0.0; 2],
                    color: [1.0; 4],
                },
                SceneVertex {
                    position: [0.0, 1.0, z],
                    uv: [0.0; 2],
                    color: [1.0; 4],
                },
            ]
        };
        let first = SceneMesh::new(vertices(0.0), vec![0, 1, 2]).unwrap();
        let second = SceneMesh::new(vertices(2.0), vec![0, 1, 2]).unwrap();
        let blended = blend_meshes(&[first], &[second], 0.5).unwrap();
        assert_eq!(blended[0].vertices()[0].position[2], 1.0);
    }
}
