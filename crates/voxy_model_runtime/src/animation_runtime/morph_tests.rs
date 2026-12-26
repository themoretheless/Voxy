//! Morph target retargeting through the shared fixed-tick runtime.
use super::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use voxy_assets::AssetId;
use voxy_model::{ModelAsset, ModelLimits};
use voxy_scene::{NodeId, SceneGraph};

/// Builds an animated skinned GLB with one active morph node per entry. Every
/// node has the same weight count; `animated` values are the two keyed weight
/// vectors at times 0 and 1 (key-major).
fn morph_glb(nodes: &[(&str, &[f32], Option<&[f32]>)]) -> Vec<u8> {
    morph_glb_with_inactive(nodes, &[])
}

/// Adds unreferenced mesh nodes outside the selected default scene. Active
/// nodes share one weight count; inactive nodes may carry morph weights even
/// when the active tree has no morph targets.
#[expect(
    clippy::too_many_lines,
    reason = "one fixture builder covers active and inactive morph node layouts"
)]
fn morph_glb_with_inactive(
    nodes: &[(&str, &[f32], Option<&[f32]>)],
    inactive: &[(&str, &[f32])],
) -> Vec<u8> {
    fn accessor(
        doc: &mut serde_json::Value,
        bytes: &mut Vec<u8>,
        values: &[f32],
        count: usize,
        kind: &str,
    ) -> usize {
        while !bytes.len().is_multiple_of(4) {
            bytes.push(0);
        }
        let offset = bytes.len();
        bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
        let view = doc["bufferViews"].as_array().unwrap().len();
        doc["bufferViews"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "buffer": 0, "byteOffset": offset, "byteLength": values.len() * 4
            }));
        let index = doc["accessors"].as_array().unwrap().len();
        let mut value = serde_json::json!({
            "bufferView": view, "componentType": 5126, "count": count, "type": kind
        });
        if kind == "VEC3" {
            value["min"] = serde_json::json!([-4., -4., -4.]);
            value["max"] = serde_json::json!([4., 4., 4.]);
        }
        doc["accessors"].as_array_mut().unwrap().push(value);
        index
    }
    let glb = gltf::binary::Glb::from_slice(include_bytes!(
        "../../../voxy_render/examples/assets/animated-triangle.glb"
    ))
    .unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&glb.json).unwrap();
    let mut bytes = glb.bin.as_deref().unwrap().to_vec();
    let active_count = nodes[0].1.len();
    assert!(nodes.iter().all(|node| node.1.len() == active_count));
    let inactive_count = inactive.first().map_or(active_count, |node| node.1.len());
    assert!(inactive.iter().all(|node| node.1.len() == inactive_count));
    assert!(active_count > 0 || inactive_count > 0);
    assert!(active_count == 0 || inactive.is_empty() || inactive_count == active_count);
    let delta = accessor(
        &mut doc,
        &mut bytes,
        &[2., 0., 0., 2., 0., 0., 2., 0., 0.],
        3,
        "VEC3",
    );
    let targets = |count: usize| {
        serde_json::json!(
            (0..count)
                .map(|_| serde_json::json!({"POSITION": delta}))
                .collect::<Vec<_>>()
        )
    };
    if active_count > 0 {
        doc["meshes"][0]["primitives"][0]["targets"] = targets(active_count);
    }
    let inactive_mesh = if active_count == 0 && inactive_count > 0 {
        let mut mesh = doc["meshes"][0].clone();
        mesh["primitives"][0]["targets"] = targets(inactive_count);
        doc["meshes"].as_array_mut().unwrap().push(mesh);
        1
    } else {
        0
    };
    let mesh_node = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .position(|node| node.get("mesh").is_some())
        .unwrap();
    let input = doc["animations"][0]["samplers"][0]["input"].clone();
    let mut active_roots = vec![0usize];
    for (index, (name, defaults, animated)) in nodes.iter().enumerate() {
        let node = if index == 0 {
            mesh_node
        } else {
            let node = serde_json::json!({"name": name, "mesh": 0, "skin": 0});
            doc["nodes"].as_array_mut().unwrap().push(node);
            let node = doc["nodes"].as_array().unwrap().len() - 1;
            active_roots.push(node);
            node
        };
        doc["nodes"][node]["name"] = serde_json::json!(name);
        doc["nodes"][node]["weights"] = serde_json::json!(defaults);
        if let Some(values) = animated {
            assert_eq!(values.len(), active_count * 2);
            let output = accessor(&mut doc, &mut bytes, values, values.len(), "SCALAR");
            let samplers = doc["animations"][0]["samplers"].as_array_mut().unwrap();
            let sampler = samplers.len();
            samplers.push(serde_json::json!({
                "input": input, "output": output, "interpolation": "LINEAR"
            }));
            doc["animations"][0]["channels"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({
                    "sampler": sampler, "target": {"node": node, "path": "weights"}
                }));
        }
    }
    for (name, defaults) in inactive {
        let node = serde_json::json!({"name": name, "mesh": inactive_mesh, "skin": 0});
        doc["nodes"].as_array_mut().unwrap().push(node);
        let node = doc["nodes"].as_array().unwrap().len() - 1;
        doc["nodes"][node]["name"] = serde_json::json!(name);
        doc["nodes"][node]["weights"] = serde_json::json!(defaults);
    }
    if !inactive.is_empty() {
        doc["scenes"] = serde_json::json!([{"nodes": active_roots}]);
        doc["scene"] = serde_json::json!(0);
    }
    doc["buffers"][0]["byteLength"] = bytes.len().into();
    gltf::binary::Glb {
        header: glb.header,
        json: serde_json::to_vec(&doc).unwrap().into(),
        bin: Some(bytes.into()),
    }
    .to_vec()
    .unwrap()
}

fn morph_model(nodes: &[(&str, &[f32], Option<&[f32]>)]) -> Arc<ModelAsset> {
    Arc::new(ModelAsset::parse_animated(&morph_glb(nodes), &[], ModelLimits::default()).unwrap())
}

fn morph_model_with_inactive(
    nodes: &[(&str, &[f32], Option<&[f32]>)],
    inactive: &[(&str, &[f32])],
) -> Arc<ModelAsset> {
    Arc::new(
        ModelAsset::parse_animated(
            &morph_glb_with_inactive(nodes, inactive),
            &[],
            ModelLimits::default(),
        )
        .unwrap(),
    )
}

/// Appends a looping "alt" clip whose morph weight channels use `values`.
fn with_alt_clip(generated: &[u8], values: &[f32]) -> Arc<ModelAsset> {
    let glb = gltf::binary::Glb::from_slice(generated).unwrap();
    let mut doc: serde_json::Value = serde_json::from_slice(&glb.json).unwrap();
    let mut bytes = glb.bin.as_deref().unwrap().to_vec();
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    let offset = bytes.len();
    bytes.extend(values.iter().flat_map(|value| value.to_le_bytes()));
    let view = doc["bufferViews"].as_array().unwrap().len();
    doc["bufferViews"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "buffer": 0, "byteOffset": offset, "byteLength": values.len() * 4
        }));
    let output = doc["accessors"].as_array().unwrap().len();
    doc["accessors"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "bufferView": view, "componentType": 5126, "count": values.len(), "type": "SCALAR"
        }));
    doc["buffers"][0]["byteLength"] = bytes.len().into();
    let mut alt = doc["animations"][0].clone();
    alt["name"] = serde_json::json!("alt");
    let weight_samplers: Vec<usize> = alt["channels"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|channel| channel["target"]["path"] == "weights")
        .map(|channel| channel["sampler"].as_u64().unwrap() as usize)
        .collect();
    assert!(!weight_samplers.is_empty());
    let samplers = alt["samplers"].as_array_mut().unwrap();
    for sampler in weight_samplers {
        samplers[sampler]["output"] = serde_json::json!(output);
    }
    doc["animations"].as_array_mut().unwrap().push(alt);
    let bytes = gltf::binary::Glb {
        header: glb.header,
        json: serde_json::to_vec(&doc).unwrap().into(),
        bin: Some(bytes.into()),
    }
    .to_vec()
    .unwrap();
    Arc::new(ModelAsset::parse_animated(&bytes, &[], ModelLimits::default()).unwrap())
}

fn profile(morphs: Vec<voxy_model::MorphRetargetProfile>) -> crate::ModelRetarget {
    crate::ModelRetarget {
        source: "source".into(),
        joints: vec![crate::RetargetJointProfile {
            source: "root".into(),
            target: "root".into(),
            rotation_basis: [0., 0., 0., 1.],
            translation_basis: [0., 0., 0., 1.],
            translation_scale: 1.,
        }],
        morphs,
    }
}

fn morph(source: &str, target: &str, scale: f32, offset: f32) -> voxy_model::MorphRetargetProfile {
    voxy_model::MorphRetargetProfile {
        source: source.into(),
        target: target.into(),
        scale,
        offset,
    }
}

struct Fixture {
    scene: SceneGraph,
    owner: NodeId,
    source: Arc<ModelAsset>,
    target: Arc<ModelAsset>,
    models: BTreeMap<AssetId, Arc<ModelAsset>>,
}

fn fixture(source: Arc<ModelAsset>, target: Arc<ModelAsset>) -> Fixture {
    let mut scene = SceneGraph::new(8);
    let owner = scene.spawn(None, Default::default()).unwrap();
    scene
        .insert_component(
            owner,
            ModelInstance {
                asset: AssetId("target".into()),
            },
        )
        .unwrap();
    scene
        .insert_component(owner, ModelAnimation::default())
        .unwrap();
    scene
        .insert_component(
            owner,
            profile(vec![
                morph("SourceFace", "TargetFace", 2., 0.25),
                morph("Ignored", "Tongue", 0.5, -0.25),
            ]),
        )
        .unwrap();
    let models = BTreeMap::from([
        (AssetId("target".into()), target.clone()),
        (AssetId("source".into()), source.clone()),
    ]);
    Fixture {
        scene,
        owner,
        source,
        target,
        models,
    }
}

fn expected_target_weights(source_weights: &[Vec<f32>]) -> Vec<Vec<f32>> {
    // SourceFace -> TargetFace: *2 + 0.25; Ignored -> Tongue: *0.5 - 0.25;
    // Unmapped target shapes default to zero.
    vec![
        source_weights[0].iter().map(|w| w * 2. + 0.25).collect(),
        source_weights[1].iter().map(|w| w * 0.5 - 0.25).collect(),
        vec![0.; source_weights[0].len()],
    ]
}

const SOURCE_NODES: [(&str, &[f32], Option<&[f32]>); 2] = [
    ("SourceFace", &[0.5, -0.25], Some(&[0., 0., 2., -1.])),
    ("Ignored", &[0.4, -0.4], Some(&[0., 0., 2., -1.])),
];
const TARGET_NODES: [(&str, &[f32], Option<&[f32]>); 3] = [
    ("TargetFace", &[0.1, 0.2], None),
    ("Tongue", &[0.3, 0.4], None),
    ("Unmapped", &[0.5, 0.6], None),
];
const TARGET_INACTIVE: [(&str, &[f32]); 1] = [("HiddenFace", &[0.7, 0.8])];

fn target_model() -> Arc<ModelAsset> {
    morph_model_with_inactive(&TARGET_NODES, &TARGET_INACTIVE)
}

#[test]
fn morph_retarget_maps_multiple_shapes_unmapped_zero_and_transition_blending() {
    let source = with_alt_clip(&morph_glb(&SOURCE_NODES), &[0., 0., 4., -2.]);
    let target = target_model();
    let Fixture {
        mut scene,
        owner,
        source,
        target,
        models,
    } = fixture(source, target);
    let mut runtime = AnimationRuntime::default();
    for _ in 0..10 {
        runtime = runtime.prepare(&scene, &models, 0.05).unwrap();
    }
    let frame = runtime.frame(owner, &target).unwrap();
    assert!(runtime.frame(owner, &source).is_none());
    assert_eq!(target.morph_nodes().len(), 3);
    assert_eq!(target.morph_property_schema().len(), 8);
    assert_eq!(frame.properties.len(), 8);
    assert_eq!(
        target.frame_weights(&frame).unwrap(),
        vec![vec![2.25, -0.75], vec![0.25, -0.5], vec![0., 0.]]
    );
    assert_eq!(frame.properties.get_float("node4.weight0"), Some(0.));
    assert_eq!(frame.properties.get_float("node4.weight1"), Some(0.));
    target.validate_morph_frame(&frame).unwrap();
    assert!((frame.pose.local()[0].translation.x - 1.0).abs() < 1e-6);

    // Web host pattern: sample source, transport pose+properties through the
    // binding, then apply target-authored overrides. Native/shared runtime must
    // produce identical target weights for the same source phase.
    let source_frame = source.sample_frame_phase(Some(0), 0.5).unwrap();
    let binding = profile(vec![
        morph("SourceFace", "TargetFace", 2., 0.25),
        morph("Ignored", "Tongue", 0.5, -0.25),
    ])
    .compile_models(&source, &target)
    .unwrap();
    let web_frame = binding.apply_pose_frame(&source_frame).unwrap();
    assert_eq!(
        target.frame_weights(&web_frame).unwrap(),
        target.frame_weights(&frame).unwrap()
    );

    // Transition to the explicit second source clip with distinct morph channels.
    scene
        .component_mut::<ModelAnimation>(owner)
        .unwrap()
        .unwrap()
        .clip = Some(1);
    scene
        .component_mut::<ModelAnimation>(owner)
        .unwrap()
        .unwrap()
        .transition_seconds = 0.5;
    runtime = runtime.prepare(&scene, &models, 0.1).unwrap();
    let blended = runtime.frame(owner, &target).unwrap();
    assert!(blended.transition_weight > 0. && blended.transition_weight < 1.);
    assert_eq!(
        target.frame_weights(&blended).unwrap().len(),
        3,
        "transitioned frame must keep the complete mapped target schema"
    );
    assert!(
        target
            .frame_weights(&blended)
            .unwrap()
            .iter()
            .all(|w| w.len() == 2 && w.iter().all(|v| v.is_finite()))
    );
    for _ in 0..5 {
        runtime = runtime.prepare(&scene, &models, 0.1).unwrap();
    }
    let completed = runtime.frame(owner, &target).unwrap();
    assert_eq!(completed.transition_weight, 1.);
    assert_eq!(runtime.is_transitioning(owner), Some(false));
    let phase = runtime.clip_phase(owner).unwrap() as f32;
    let expected = expected_target_weights(&source.sample_weights(Some(1), phase).unwrap());
    assert_eq!(target.frame_weights(&completed).unwrap(), expected);
    target.validate_morph_frame(&completed).unwrap();
}

fn clip_key(
    source: &Arc<ModelAsset>,
    target: &Arc<ModelAsset>,
    clip: &Arc<voxy_animation::AnimationClip>,
    property: Option<&Arc<voxy_animation::PropertyClip>>,
) -> Option<String> {
    for (name, model) in [("source", source), ("target", target)] {
        if let Some(index) = model.animations.iter().position(|c| Arc::ptr_eq(c, clip)) {
            if property.is_some() && !model.has_morph() {
                return None;
            }
            return Some(format!("{name}:{index}:{}", u8::from(property.is_some())));
        }
    }
    None
}

fn resolve_clip(
    source: &Arc<ModelAsset>,
    target: &Arc<ModelAsset>,
    key: &str,
) -> Option<(
    Arc<voxy_animation::AnimationClip>,
    Option<Arc<voxy_animation::PropertyClip>>,
)> {
    let mut parts = key.split(':');
    let name = parts.next()?;
    let index = parts.next()?.parse::<usize>().ok()?;
    let has_property = parts.next()?.parse::<u8>().ok()?;
    let model = if name == "source" { source } else { target };
    let clip = model.animations.get(index)?.clone();
    let property = match has_property {
        0 => None,
        1 if model.has_morph() => Some(Arc::new(model.property_clip(index).ok()?.clone())),
        _ => return None,
    };
    Some((clip, property))
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "covers continuation plus profile/binding tamper and legacy-morph rejection"
)]
fn morph_retarget_checkpoint_continues_frames_and_rejects_morph_binding_tamper() {
    let source = morph_model(&SOURCE_NODES);
    let target = target_model();
    let Fixture {
        scene,
        owner,
        source,
        target,
        models,
    } = fixture(source, target);
    let mut original = AnimationRuntime::default();
    for _ in 0..7 {
        original = original.prepare(&scene, &models, 0.05).unwrap();
    }
    let saved = original
        .checkpoint(
            &scene,
            |_| Some(voxy_scene::ObjectId("owner".into())),
            |model| {
                if Arc::ptr_eq(model, &target) {
                    Some("target".into())
                } else if Arc::ptr_eq(model, &source) {
                    Some("source".into())
                } else {
                    None
                }
            },
            |clip, property| clip_key(&source, &target, clip, property),
            4 * 1024 * 1024,
        )
        .unwrap();
    let json = saved.to_json(4 * 1024 * 1024).unwrap();
    assert!(json.contains("\"morphs\""));

    let load = |saved: &super::checkpoint::AnimationRuntimeCheckpoint,
                scene: &SceneGraph,
                owner: NodeId,
                source: &Arc<ModelAsset>,
                target: &Arc<ModelAsset>| {
        saved.prepare(
            scene,
            |id| (id.0 == "owner").then_some(owner),
            |key| match key {
                "source" => Some(source.clone()),
                "target" => Some(target.clone()),
                _ => None,
            },
            |key| resolve_clip(source, target, key),
            4 * 1024 * 1024,
        )
    };
    let mut resumed = load(&saved, &scene, owner, &source, &target).unwrap();
    assert_eq!(
        target
            .frame_weights(&original.frame(owner, &target).unwrap())
            .unwrap(),
        target
            .frame_weights(&resumed.frame(owner, &target).unwrap())
            .unwrap()
    );
    for _ in 0..8 {
        original = original.prepare(&scene, &models, 0.05).unwrap();
        resumed = resumed.prepare(&scene, &models, 0.05).unwrap();
        assert_eq!(
            target
                .frame_weights(&original.frame(owner, &target).unwrap())
                .unwrap(),
            target
                .frame_weights(&resumed.frame(owner, &target).unwrap())
                .unwrap()
        );
    }

    let mut corrupt: serde_json::Value = serde_json::from_str(&json).unwrap();
    corrupt["owners"][0]["profile"]["morphs"][0]["scale"] = serde_json::json!(3.0);
    let bad = super::checkpoint::AnimationRuntimeCheckpoint::from_json(
        &corrupt.to_string(),
        4 * 1024 * 1024,
    )
    .unwrap();
    let error = load(&bad, &scene, owner, &source, &target).err().unwrap();
    assert!(
        error.to_string().contains("morph binding disagrees"),
        "unexpected restore error: {error:?}"
    );
    let mut corrupt: serde_json::Value = serde_json::from_str(&json).unwrap();
    corrupt["owners"][0]["binding"]["morphs"]["mappings"][0]["scale"] = serde_json::json!(0);
    let bad = super::checkpoint::AnimationRuntimeCheckpoint::from_json(
        &corrupt.to_string(),
        4 * 1024 * 1024,
    )
    .unwrap();
    assert!(load(&bad, &scene, owner, &source, &target).is_err());
    // Legacy morphless profile + morphless binding on morph-capable revisions:
    // restore must recompile the profile like portable restore does rather than
    // silently accepting the schema-incompatible checkpoint.
    let mut corrupt: serde_json::Value = serde_json::from_str(&json).unwrap();
    corrupt["owners"][0]["profile"]
        .as_object_mut()
        .unwrap()
        .remove("morphs");
    corrupt["owners"][0]["binding"]
        .as_object_mut()
        .unwrap()
        .remove("morphs");
    let bad = super::checkpoint::AnimationRuntimeCheckpoint::from_json(
        &corrupt.to_string(),
        4 * 1024 * 1024,
    )
    .unwrap();
    let error = load(&bad, &scene, owner, &source, &target).err().unwrap();
    assert!(
        error.to_string().contains("explicit shape mapping"),
        "unexpected restore error: {error:?}"
    );
}

#[test]
fn morph_retarget_portable_bindings_restore_and_reject_mapping_tamper() {
    let source = morph_model(&SOURCE_NODES);
    let target = target_model();
    let Fixture {
        scene,
        owner,
        source,
        target,
        models,
    } = fixture(source, target);
    let mut runtime = AnimationRuntime::default();
    for _ in 0..6 {
        runtime = runtime.prepare(&scene, &models, 0.05).unwrap();
    }
    let text = runtime
        .capture_portable(
            &scene,
            |_| Some(voxy_scene::ObjectId("owner".into())),
            &models,
            4 * 1024 * 1024,
        )
        .unwrap()
        .unwrap();
    let mut restored = AnimationRuntime::restore_portable(
        &scene,
        |id| (id.0 == "owner").then_some(owner),
        &models,
        Some(&text),
        4 * 1024 * 1024,
    )
    .unwrap();
    assert_eq!(
        target
            .frame_weights(&runtime.frame(owner, &target).unwrap())
            .unwrap(),
        target
            .frame_weights(&restored.frame(owner, &target).unwrap())
            .unwrap()
    );
    for _ in 0..4 {
        runtime = runtime.prepare(&scene, &models, 0.05).unwrap();
        restored = restored.prepare(&scene, &models, 0.05).unwrap();
        assert_eq!(
            target
                .frame_weights(&runtime.frame(owner, &target).unwrap())
                .unwrap(),
            target
                .frame_weights(&restored.frame(owner, &target).unwrap())
                .unwrap()
        );
    }
    let mut corrupt: serde_json::Value = serde_json::from_str(&text).unwrap();
    corrupt["owners"][0]["profile"]["morphs"][0]["target"] = serde_json::json!("Unmapped");
    let error = AnimationRuntime::restore_portable(
        &scene,
        |id| (id.0 == "owner").then_some(owner),
        &models,
        Some(&corrupt.to_string()),
        4 * 1024 * 1024,
    )
    .err()
    .unwrap();
    assert!(
        error.to_string().contains("portable animation differs")
            || error.to_string().contains("portable binding differs"),
        "unexpected portable error: {error:?}"
    );
    let mut corrupt: serde_json::Value = serde_json::from_str(&text).unwrap();
    corrupt["owners"][0]["binding"]["morphs"]["target_schema"] = serde_json::json!([
        "node1.weight0",
        "node1.weight1",
        "node2.weight0",
        "node2.weight1"
    ]);
    let error = AnimationRuntime::restore_portable(
        &scene,
        |id| (id.0 == "owner").then_some(owner),
        &models,
        Some(&corrupt.to_string()),
        4 * 1024 * 1024,
    )
    .err()
    .unwrap();
    assert!(
        error.to_string().contains("portable binding differs"),
        "unexpected portable error: {error:?}"
    );
    // The source owner itself is never accepted as a target frame.
    assert!(restored.frame(owner, &source).is_none());
    assert_eq!(
        restored.frame(owner, &target).unwrap().transition_weight,
        1.
    );
}

#[test]
fn morph_retarget_reports_invalid_shared_models_and_no_morph_profiles_stay_unchanged() {
    let source = morph_model(&SOURCE_NODES);
    let target = target_model();
    let (mut scene, owner) = {
        let mut scene = SceneGraph::new(8);
        let owner = scene.spawn(None, Default::default()).unwrap();
        scene
            .insert_component(
                owner,
                ModelInstance {
                    asset: AssetId("rig".into()),
                },
            )
            .unwrap();
        scene
            .insert_component(owner, ModelAnimation::default())
            .unwrap();
        (scene, owner)
    };
    let plain = Arc::new(
        ModelAsset::parse_animated(
            include_bytes!("../../../voxy_render/examples/assets/animated-triangle.glb"),
            &[],
            ModelLimits::default(),
        )
        .unwrap(),
    );
    let models = BTreeMap::from([(AssetId("rig".into()), plain.clone())]);
    let runtime = AnimationRuntime::default();
    let accepted = runtime.prepare(&scene, &models, 0.05).unwrap();
    let frame = accepted.frame(owner, &plain).unwrap();
    assert!(frame.properties.is_empty());

    // A morph-capable target without an explicit mapping is still rejected on
    // initial preparation, and the accepted runtime is left untouched.
    scene.insert_component(owner, profile(Vec::new())).unwrap();
    scene
        .component_mut::<ModelInstance>(owner)
        .unwrap()
        .unwrap()
        .asset = AssetId("target".into());
    let models = BTreeMap::from([
        (AssetId("target".into()), target.clone()),
        (AssetId("source".into()), source.clone()),
    ]);
    let error = runtime.prepare(&scene, &models, 0.05).err().unwrap();
    assert!(
        error.to_string().contains("explicit shape mapping"),
        "unexpected error: {error:?}"
    );
    assert!(accepted.frame(owner, &plain).is_some());
}
