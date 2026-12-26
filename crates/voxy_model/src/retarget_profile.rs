//! Persisted, explicit retarget authoring data; compiled rig bindings stay immutable.
use crate::{ModelAsset, ModelError, fail};
use std::sync::Arc;
use voxy_animation::{
    RetargetBinding, RetargetJoint, RetargetMorphBinding, RetargetMorphMapping, Skeleton,
};

/// Explicit authored shape mapping capacity, matching the property track budget.
pub const MAX_MORPH_MAPPINGS: usize = voxy_animation::MAX_PROPERTY_TRACKS;

fn identity_basis() -> [f32; 4] {
    [0., 0., 0., 1.]
}
fn unit_scale() -> f32 {
    1.
}
fn zero_offset() -> f32 {
    0.
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetargetJointProfile {
    pub source: String,
    pub target: String,
    #[serde(default = "identity_basis")]
    pub rotation_basis: [f32; 4],
    #[serde(default = "identity_basis")]
    pub translation_basis: [f32; 4],
    #[serde(default = "unit_scale")]
    pub translation_scale: f32,
}
/// One explicit morph-node mapping. Source and target names are exact unique
/// authored node names in the two immutable model revisions. Every weight of
/// the source node is transported to the matching weight of the target node as
/// `value * scale + offset`; weight counts must match.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MorphRetargetProfile {
    pub source: String,
    pub target: String,
    #[serde(default = "unit_scale")]
    pub scale: f32,
    #[serde(default = "zero_offset")]
    pub offset: f32,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelRetarget {
    pub source: String,
    pub joints: Vec<RetargetJointProfile>,
    /// Explicit morph shape mapping. Empty keeps legacy no-morph profiles
    /// byte-identical and is rejected when either model owns morph shapes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub morphs: Vec<MorphRetargetProfile>,
}
impl ModelRetarget {
    /// Validates authored data even while asynchronous model imports are pending.
    pub fn validate(&self) -> Result<(), ModelError> {
        let valid_name =
            |name: &str| !name.is_empty() && name.len() <= 1024 && !name.contains('\0');
        if !valid_name(&self.source)
            || self.joints.is_empty()
            || self.joints.len() > voxy_animation::MAX_JOINTS
        {
            return Err(fail("invalid retarget source or joint capacity"));
        }
        let mut source_names = std::collections::BTreeSet::new();
        let mut target_names = std::collections::BTreeSet::new();
        for joint in &self.joints {
            let rotation = glam::Quat::from_array(joint.rotation_basis);
            let translation = glam::Quat::from_array(joint.translation_basis);
            if !valid_name(&joint.source)
                || !valid_name(&joint.target)
                || !source_names.insert(&joint.source)
                || !target_names.insert(&joint.target)
                || !rotation.is_finite()
                || !rotation.is_normalized()
                || !translation.is_finite()
                || !translation.is_normalized()
                || !joint.translation_scale.is_finite()
                || !(0. ..=1e6).contains(&joint.translation_scale)
            {
                return Err(fail("invalid retarget joint profile"));
            }
        }
        if self.morphs.len() > MAX_MORPH_MAPPINGS {
            return Err(fail("invalid retarget morph mapping capacity"));
        }
        let mut morph_sources = std::collections::BTreeSet::new();
        let mut morph_targets = std::collections::BTreeSet::new();
        for morph in &self.morphs {
            if !valid_name(&morph.source)
                || !valid_name(&morph.target)
                || !morph_sources.insert(&morph.source)
                || !morph_targets.insert(&morph.target)
                || !morph.scale.is_finite()
                || !(0. ..=1e6).contains(&morph.scale)
                || !morph.offset.is_finite()
                || !(-1e6..=1e6).contains(&morph.offset)
            {
                return Err(fail("invalid retarget morph profile"));
            }
        }
        Ok(())
    }
    /// Compiles and validates the explicit morph shape mapping into runtime
    /// channel metadata. Absent mappings yield `None`; morph-unaware profiles
    /// remain unaffected. Callers that sample both models use the binding
    /// compiled by [`Self::compile_models`], which embeds this mapping.
    /// # Errors
    /// Rejects absent/non-morph/ambiguous names, mismatched weight counts,
    /// duplicate node ownership and invalid scales or offsets.
    pub fn compile_morphs(
        &self,
        source: &ModelAsset,
        target: &ModelAsset,
    ) -> Result<Option<RetargetMorphBinding>, ModelError> {
        self.validate()?;
        if self.morphs.is_empty() {
            return Ok(None);
        }
        if !source.has_morph() || !target.has_morph() {
            return Err(fail(
                "retarget morph mapping requires morph-capable source and target models",
            ));
        }
        let source_nodes = source.morph_nodes();
        let target_nodes = target.morph_nodes();
        // Frame validation requires the complete imported property schema,
        // including morph mesh nodes outside the selected scene.
        let target_schema = target.morph_property_schema();
        if target_schema.is_empty() {
            return Err(fail("target model has no morph weights"));
        }
        let mut mappings = Vec::with_capacity(self.morphs.len());
        let mut used_source_nodes = std::collections::BTreeSet::new();
        let mut used_target_nodes = std::collections::BTreeSet::new();
        for morph in &self.morphs {
            let source_node = source
                .resolve_morph_node_name(&morph.source)
                .map_err(|error| {
                    fail(format!(
                        "invalid retarget source morph {:?}: {error}",
                        morph.source
                    ))
                })?;
            let target_node = target
                .resolve_morph_node_name(&morph.target)
                .map_err(|error| {
                    fail(format!(
                        "invalid retarget target morph {:?}: {error}",
                        morph.target
                    ))
                })?;
            let source_morph = source_nodes
                .iter()
                .find(|node| node.source_node == source_node)
                .ok_or_else(|| fail("retarget source morph node has no weights"))?;
            let target_morph = target_nodes
                .iter()
                .find(|node| node.source_node == target_node)
                .ok_or_else(|| fail("retarget target morph node has no weights"))?;
            let source_count = source_morph.weights.len();
            let target_count = target_morph.weights.len();
            if source_count == 0 || source_count != target_count {
                return Err(fail("retarget morph weight count mismatch"));
            }
            if !used_source_nodes.insert(source_node) || !used_target_nodes.insert(target_node) {
                return Err(fail("duplicate retarget morph node ownership"));
            }
            let source_names = (0..source_count)
                .map(|weight| {
                    Arc::from(crate::morph::morph_weight_property_name(
                        source_node,
                        weight,
                    ))
                })
                .collect();
            let target_names = (0..target_count)
                .map(|weight| {
                    Arc::from(crate::morph::morph_weight_property_name(
                        target_node,
                        weight,
                    ))
                })
                .collect();
            mappings.push(RetargetMorphMapping {
                source_node,
                target_node,
                source: source_names,
                target: target_names,
                scale: morph.scale,
                offset: morph.offset,
            });
        }
        RetargetMorphBinding::new(mappings, target_schema)
            .map(Some)
            .map_err(|error| fail(error.to_string()))
    }
    /// Resolves public imported bone names before binding canonical skeleton names.
    pub fn compile_models(
        &self,
        source: &ModelAsset,
        target: &ModelAsset,
    ) -> Result<RetargetBinding, ModelError> {
        self.validate()?;
        let morphs = self.compile_morphs(source, target)?;
        if morphs.is_none() && (source.has_morph() || target.has_morph()) {
            return Err(fail("morph retargeting needs an explicit shape mapping"));
        }
        let mapping = self
            .joints
            .iter()
            .map(|joint| {
                let source_index = source.resolve_joint_name(&joint.source)?;
                let target_index = target.resolve_joint_name(&joint.target)?;
                Ok(RetargetJoint {
                    source: source.skeleton.joints()[usize::from(source_index)]
                        .name
                        .clone(),
                    target: target.skeleton.joints()[usize::from(target_index)]
                        .name
                        .clone(),
                    rotation_basis: glam::Quat::from_array(joint.rotation_basis),
                    translation_basis: glam::Quat::from_array(joint.translation_basis),
                    translation_scale: joint.translation_scale,
                })
            })
            .collect::<Result<Vec<_>, ModelError>>()?;
        let binding = RetargetBinding::new(&source.skeleton, &target.skeleton, &mapping)
            .map_err(|error| fail(error.to_string()))?;
        match morphs {
            Some(morphs) => binding
                .with_morph_binding(morphs)
                .map_err(|error| fail(error.to_string())),
            None => Ok(binding),
        }
    }
    /// Map the original clip into the target parent's static frame, including
    /// bind offsets and the common scale. Use the binding compiled from this
    /// profile and these two models. The resulting axes are in the source rig.
    pub fn root_similarity(
        &self,
        source: &ModelAsset,
        target: &ModelAsset,
        binding: &RetargetBinding,
        joint: u16,
        axes: [bool; 3],
    ) -> Result<voxy_animation::RetargetRootSimilarity, ModelError> {
        let mapping = binding
            .root_similarity_enclosure(joint, axes)
            .map_err(|error| fail(error.to_string()))?;
        validate_retarget_motion_parents(target, source, self, mapping.target_joint)?;
        let (frame, scale) = crate::static_parent_similarity_enclosure(
            target,
            mapping.target_joint,
            |_, parent| Ok(parent.bind_local),
        )?;
        mapping
            .in_parent(frame, scale)
            .map_err(|error| fail(error.to_string()))
    }

    pub fn compile(
        &self,
        source: &Skeleton,
        target: &Skeleton,
    ) -> Result<RetargetBinding, ModelError> {
        self.validate()?;
        if !self.morphs.is_empty() {
            return Err(fail("morph retargeting requires model assets"));
        }
        let mapping: Vec<_> = self
            .joints
            .iter()
            .map(|joint| RetargetJoint {
                source: Arc::from(joint.source.as_str()),
                target: Arc::from(joint.target.as_str()),
                rotation_basis: glam::Quat::from_array(joint.rotation_basis),
                translation_basis: glam::Quat::from_array(joint.translation_basis),
                translation_scale: joint.translation_scale,
            })
            .collect();
        RetargetBinding::new(source, target, &mapping).map_err(|error| fail(error.to_string()))
    }
}

use crate::{ModelAnimation, constant_parent_basis};
// A mapped ancestor must retain its bind transform across source clips and fades.
// Unmapped target ancestors are bind pose by the retarget contract.
pub fn retarget_parent_basis(
    target: &ModelAsset,
    source: &ModelAsset,
    profile: &crate::ModelRetarget,
    root: u16,
    rotation: bool,
) -> Result<(glam::Mat4, glam::DQuat, f64), ModelError> {
    validate_retarget_motion_parents(target, source, profile, root)?;
    constant_parent_basis(
        target,
        &ModelAnimation {
            clip: None,
            root_motion_rotation: rotation,
            ..Default::default()
        },
        root,
    )
}

pub fn validate_retarget_motion_parents(
    target: &ModelAsset,
    source: &ModelAsset,
    profile: &crate::ModelRetarget,
    root: u16,
) -> Result<(), ModelError> {
    let mut parent = target
        .skeleton
        .joints()
        .get(usize::from(root))
        .ok_or_else(|| fail("invalid retarget root motion joint"))?
        .parent;
    while let Some(index) = parent {
        for mapping in &profile.joints {
            if target.resolve_joint_name(&mapping.target)? == index {
                let source_index = usize::from(source.resolve_joint_name(&mapping.source)?);
                if source
                    .animations
                    .iter()
                    .any(|clip| !clip.joint_uses_bind_pose(source_index))
                {
                    return Err(fail(
                        "retarget motion parent is animated; interval basis is unproved",
                    ));
                }
            }
        }
        parent = target.skeleton.joints()[usize::from(index)].parent;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ModelLimits;

    /// Builds an animated skinned GLB with one active morph node per entry.
    /// Every node has the same weight count; `animated` values are the two keyed
    /// weight vectors at times 0 and 1 (key-major).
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
            let mut value = serde_json::json!({"bufferView": view, "componentType": 5126, "count": count, "type": kind});
            if kind == "VEC3" {
                value["min"] = serde_json::json!([-4., -4., -4.]);
                value["max"] = serde_json::json!([4., 4., 4.]);
            }
            doc["accessors"].as_array_mut().unwrap().push(value);
            index
        }
        let glb = gltf::binary::Glb::from_slice(include_bytes!(
            "../../voxy_render/examples/assets/animated-triangle.glb"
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

    fn morph_model(nodes: &[(&str, &[f32], Option<&[f32]>)]) -> ModelAsset {
        ModelAsset::parse_animated(&morph_glb(nodes), &[], ModelLimits::default()).unwrap()
    }

    fn morph_model_with_inactive(
        nodes: &[(&str, &[f32], Option<&[f32]>)],
        inactive: &[(&str, &[f32])],
    ) -> ModelAsset {
        ModelAsset::parse_animated(
            &morph_glb_with_inactive(nodes, inactive),
            &[],
            ModelLimits::default(),
        )
        .unwrap()
    }

    fn plain_model() -> ModelAsset {
        ModelAsset::parse_animated(
            include_bytes!("../../voxy_render/examples/assets/animated-triangle.glb"),
            &[],
            ModelLimits::default(),
        )
        .unwrap()
    }

    fn joint(source: &str, target: &str) -> RetargetJointProfile {
        RetargetJointProfile {
            source: source.into(),
            target: target.into(),
            rotation_basis: identity_basis(),
            translation_basis: identity_basis(),
            translation_scale: 1.,
        }
    }

    fn profile(morphs: Vec<MorphRetargetProfile>) -> ModelRetarget {
        ModelRetarget {
            source: "source".into(),
            joints: vec![joint("root", "root")],
            morphs,
        }
    }

    fn morph(source: &str, target: &str, scale: f32, offset: f32) -> MorphRetargetProfile {
        MorphRetargetProfile {
            source: source.into(),
            target: target.into(),
            scale,
            offset,
        }
    }

    #[test]
    fn legacy_profiles_default_empty_morphs_and_serialize_byte_identically() {
        let legacy: ModelRetarget = serde_json::from_value(serde_json::json!({
            "source": "walk.glb",
            "joints": [{"source": "hip", "target": "pelvis"}]
        }))
        .unwrap();
        assert!(legacy.morphs.is_empty());
        legacy.validate().unwrap();
        let encoded = serde_json::to_string(&legacy).unwrap();
        assert!(!encoded.contains("morphs"));
        assert_eq!(
            serde_json::from_str::<ModelRetarget>(&encoded).unwrap(),
            legacy
        );

        let mapped: ModelRetarget = serde_json::from_value(serde_json::json!({
            "source": "walk.glb",
            "joints": [{"source": "hip", "target": "pelvis"}],
            "morphs": [{"source": "smile", "target": "grin"}]
        }))
        .unwrap();
        mapped.validate().unwrap();
        assert_eq!(mapped.morphs[0].scale, 1.);
        assert_eq!(mapped.morphs[0].offset, 0.);
        let encoded = serde_json::to_string(&mapped).unwrap();
        assert!(encoded.contains("\"morphs\""));
        assert_eq!(
            serde_json::from_str::<ModelRetarget>(&encoded).unwrap(),
            mapped
        );
        assert!(
            serde_json::from_value::<MorphRetargetProfile>(serde_json::json!({
                "source": "smile", "target": "grin", "unknown": 1
            }))
            .is_err()
        );
        assert!(
            serde_json::from_value::<ModelRetarget>(serde_json::json!({
                "source": "walk.glb",
                "joints": [{"source": "hip", "target": "pelvis"}],
                "unknown": []
            }))
            .is_err()
        );
    }

    #[test]
    fn morph_profile_validation_rejects_bad_names_duplicates_scales_offsets_and_capacity() {
        let valid = profile(vec![morph("Face", "Visage", 2., 0.5)]);
        valid.validate().unwrap();
        for bad in [
            profile(vec![morph("", "Visage", 1., 0.)]),
            profile(vec![morph("Face", "", 1., 0.)]),
            profile(vec![
                morph("Face", "Visage", 1., 0.),
                morph("Face", "Other", 1., 0.),
            ]),
            profile(vec![
                morph("Face", "Visage", 1., 0.),
                morph("Other", "Visage", 1., 0.),
            ]),
            profile(vec![morph("Face", "Visage", f32::NAN, 0.)]),
            profile(vec![morph("Face", "Visage", f32::INFINITY, 0.)]),
            profile(vec![morph("Face", "Visage", -0.1, 0.)]),
            profile(vec![morph("Face", "Visage", 1e6 + 1., 0.)]),
            profile(vec![morph("Face", "Visage", 1., f32::NAN)]),
            profile(vec![morph("Face", "Visage", 1., 1e6 + 1.)]),
            profile(vec![morph("Face", "Visage", 1., -1e6 - 1.)]),
        ] {
            assert!(bad.validate().is_err());
        }
        let too_many = profile(
            (0..=MAX_MORPH_MAPPINGS)
                .map(|index| morph(&format!("src{index}"), &format!("dst{index}"), 1., 0.))
                .collect(),
        );
        assert!(too_many.validate().is_err());
        let mut at_capacity = profile(vec![morph("Face", "Visage", 1., 0.)]);
        at_capacity.joints.clear();
        assert!(at_capacity.validate().is_err());
    }

    #[test]
    fn compile_requires_and_validates_explicit_morph_nodes_and_weight_counts() {
        let source = morph_model(&[("SourceFace", &[0.5, -0.25], Some(&[0., 0., 2., -1.]))]);
        let target = morph_model(&[
            ("TargetFace", &[0.1, 0.2], None),
            ("Unmapped", &[0.3, 0.4], None),
        ]);
        assert!(
            profile(Vec::new())
                .compile_models(&source, &target)
                .is_err()
        );
        let error = profile(Vec::new())
            .compile_models(&source, &target)
            .unwrap_err();
        assert!(error.0.contains("explicit shape mapping"));
        for bad in [
            morph("Missing", "TargetFace", 1., 0.),
            morph("SourceFace", "Missing", 1., 0.),
            morph("root", "TargetFace", 1., 0.),
        ] {
            let error = profile(vec![bad])
                .compile_models(&source, &target)
                .unwrap_err();
            assert!(
                error.0.contains("invalid retarget source morph")
                    || error.0.contains("invalid retarget target morph"),
                "unexpected error: {error}"
            );
        }
        let wrong_count = morph_model(&[("TargetFace", &[0.5], None)]);
        let error = profile(vec![morph("SourceFace", "TargetFace", 1., 0.)])
            .compile_models(&source, &wrong_count)
            .unwrap_err();
        assert!(
            error.0.contains("weight count mismatch"),
            "unexpected error: {error}"
        );
        let plain = plain_model();
        let error = profile(vec![morph("SourceFace", "TargetFace", 1., 0.)])
            .compile_models(&source, &plain)
            .unwrap_err();
        assert!(
            error.0.contains("morph-capable"),
            "unexpected error: {error}"
        );
        let error = profile(vec![morph("Face", "Visage", 1., 0.)])
            .compile_models(&plain, &plain)
            .unwrap_err();
        assert!(
            error.0.contains("morph-capable"),
            "unexpected error: {error}"
        );
        let error = profile(vec![morph("Face", "Visage", 1., 0.)])
            .compile(&source.skeleton, &target.skeleton)
            .unwrap_err();
        assert!(error.0.contains("requires model assets"));

        let compiled = profile(vec![morph("SourceFace", "TargetFace", 2., 0.25)])
            .compile_models(&source, &target)
            .unwrap();
        let morphs = compiled.morph_binding().unwrap();
        assert_eq!(morphs.len(), 1);
        assert_eq!(morphs.mappings()[0].source_node, 1);
        assert_eq!(morphs.mappings()[0].target_node, 1);
        assert_eq!(morphs.mappings()[0].scale, 2.);
        assert_eq!(morphs.mappings()[0].offset, 0.25);
        assert_eq!(morphs.mappings()[0].source.len(), 2);
        assert_eq!(morphs.mappings()[0].target.len(), 2);
        assert_eq!(morphs.target_schema().len(), 4);
        assert!(morphs.target_schema().contains(&Arc::from("node2.weight1")));
    }

    #[test]
    fn compiled_morph_transport_maps_values_ignores_unmapped_and_defaults_unmapped_zero() {
        let source = morph_model(&[
            ("SourceFace", &[0.5, -0.25], Some(&[0., 0., 2., -1.])),
            ("Ignored", &[0.4, -0.4], Some(&[0., 0., 2., -1.])),
        ]);
        let target = morph_model(&[
            ("TargetFace", &[0.1, 0.2], None),
            ("Unmapped", &[0.3, 0.4], None),
        ]);
        let compiled = profile(vec![morph("SourceFace", "TargetFace", 2., 0.25)])
            .compile_models(&source, &target)
            .unwrap();
        let mut animator = source.animator(0).unwrap();
        let frame = animator.advance_wall(source.skeleton(), 0.5).unwrap();
        assert_eq!(
            source.frame_weights(&frame).unwrap(),
            vec![vec![1., -0.5], vec![1., -0.5]]
        );
        let mapped = compiled.apply_pose_frame(&frame).unwrap();
        assert_eq!(
            target.frame_weights(&mapped).unwrap(),
            vec![vec![2.25, -0.75], vec![0., 0.]]
        );
        target.validate_morph_frame(&mapped).unwrap();
        let keys: Vec<_> = mapped
            .properties
            .entries()
            .iter()
            .map(|(name, value)| (name.to_string(), *value))
            .collect();
        assert_eq!(
            keys,
            vec![
                (
                    "node1.weight0".into(),
                    voxy_animation::PropertyValue::Float(2.25)
                ),
                (
                    "node1.weight1".into(),
                    voxy_animation::PropertyValue::Float(-0.75)
                ),
                (
                    "node2.weight0".into(),
                    voxy_animation::PropertyValue::Float(0.)
                ),
                (
                    "node2.weight1".into(),
                    voxy_animation::PropertyValue::Float(0.)
                ),
            ]
        );
        // Root extraction transports the same mapped morph channels.
        let mapped_root = compiled.apply_frame(&frame).unwrap();
        assert_eq!(
            target.frame_weights(&mapped_root).unwrap(),
            vec![vec![2.25, -0.75], vec![0., 0.]]
        );
        // A frame without the mapped source schema is rejected rather than
        // silently substituting bind defaults.
        let mut missing = frame.clone();
        missing.properties = Default::default();
        assert!(compiled.apply_pose_frame(&missing).is_err());
    }

    #[test]
    fn compiled_morph_transport_rejects_nonfinite_scaled_weights_and_preserves_no_morph_frames() {
        let source = morph_model(&[("SourceFace", &[1e35, -1e35], None)]);
        let target = morph_model(&[("TargetFace", &[0.5, -0.5], None)]);
        let compiled = profile(vec![morph("SourceFace", "TargetFace", 1e6, 0.)])
            .compile_models(&source, &target)
            .unwrap();
        let frame = source.bind_frame().unwrap();
        let error = compiled.apply_pose_frame(&frame).unwrap_err();
        assert_eq!(error, voxy_animation::AnimationError::NumericalOverflow);

        // Models without morphs compile without a morph binding and transport
        // properties byte-identically.
        let plain = plain_model();
        let mut plain_prof = profile(Vec::new());
        plain_prof.joints = vec![joint("root", "root")];
        let no_morph = plain_prof.compile_models(&plain, &plain).unwrap();
        assert!(no_morph.morph_binding().is_none());
        let mut animator = plain.animator(0).unwrap();
        let frame = animator.advance_wall(plain.skeleton(), 0.5).unwrap();
        let mapped = no_morph.apply_pose_frame(&frame).unwrap();
        assert_eq!(mapped.properties, frame.properties);
        let mapped = no_morph.apply_frame(&frame).unwrap();
        assert_eq!(mapped.properties, frame.properties);
        let checkpoint = no_morph.checkpoint(65536).unwrap().to_json(65536).unwrap();
        assert!(!checkpoint.contains("morphs"));
    }

    #[test]
    fn morph_schema_includes_inactive_nodes_and_rejects_only_inactive_targets() {
        let source = morph_model(&[("SourceFace", &[0.5, -0.25], Some(&[0., 0., 2., -1.]))]);
        let target = morph_model_with_inactive(
            &[("TargetFace", &[0.1, 0.2], None)],
            &[("HiddenFace", &[0.3, 0.4])],
        );
        assert_eq!(target.morph_nodes().len(), 1);
        assert_eq!(target.morph_property_schema().len(), 4);
        assert!(
            target
                .morph_property_schema()
                .iter()
                .any(|name| name.as_ref() == "node2.weight0")
        );
        let compiled = profile(vec![morph("SourceFace", "TargetFace", 2., 0.25)])
            .compile_models(&source, &target)
            .unwrap();
        let morphs = compiled.morph_binding().unwrap();
        assert_eq!(morphs.target_schema().len(), 4);
        assert!(
            morphs
                .target_schema()
                .iter()
                .any(|name| name.as_ref() == "node2.weight1")
        );
        let mut animator = source.animator(0).unwrap();
        let frame = animator.advance_wall(source.skeleton(), 0.5).unwrap();
        let mapped = compiled.apply_pose_frame(&frame).unwrap();
        assert_eq!(
            target.frame_weights(&mapped).unwrap(),
            vec![vec![2.25, -0.75]]
        );
        assert_eq!(mapped.properties.len(), 4);
        assert_eq!(mapped.properties.get_float("node2.weight0"), Some(0.));
        assert_eq!(mapped.properties.get_float("node2.weight1"), Some(0.));
        target.validate_morph_frame(&mapped).unwrap();

        // Only-inactive morph target: morph defaults exist, but no active morph
        // node can be mapped. Missing mapping keeps the explicit-mapping error;
        // any mapping is rejected as an unresolved morph node.
        let inactive_only =
            morph_model_with_inactive(&[("Plain", &[], None)], &[("HiddenFace", &[0.3, 0.4])]);
        assert!(inactive_only.has_morph());
        assert!(inactive_only.morph_nodes().is_empty());
        assert_eq!(inactive_only.morph_property_schema().len(), 2);
        let error = profile(Vec::new())
            .compile_models(&source, &inactive_only)
            .unwrap_err();
        assert!(
            error.0.contains("explicit shape mapping"),
            "unexpected error: {error}"
        );
        for mapping in [
            morph("SourceFace", "HiddenFace", 1., 0.),
            morph("SourceFace", "Plain", 1., 0.),
        ] {
            let error = profile(vec![mapping])
                .compile_models(&source, &inactive_only)
                .unwrap_err();
            assert!(
                error.0.contains("invalid retarget target morph"),
                "unexpected error: {error}"
            );
        }
    }
}
