//! Persist actual compiled mapping and calibrated reference, not a replacement profile.
use super::*;
use crate::{AnimatorCheckpointError, PoseCheckpoint};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mapping {
    source: usize,
    target: usize,
    rotation: [u32; 4],
    translation: [u32; 4],
    scale: u32,
    root_nonzero: Option<[[bool; 3]; 3]>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MorphMapping {
    source_node: usize,
    target_node: usize,
    source: Vec<String>,
    target: Vec<String>,
    scale: u32,
    offset: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MorphCheckpoint {
    mappings: Vec<MorphMapping>,
    target_schema: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetargetBindingCheckpoint {
    version: u32,
    mapping: Vec<Mapping>,
    target_reference: Option<PoseCheckpoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    morphs: Option<MorphCheckpoint>,
}
impl RetargetBinding {
    /// Rigs are externally identified immutable revisions. Canonical joint indices
    /// retain the compiled mapping even when authoring names are supplied elsewhere.
    /// # Errors
    /// Rejects an exceeded encoded byte budget.
    pub fn checkpoint(
        &self,
        max_bytes: usize,
    ) -> Result<RetargetBindingCheckpoint, AnimatorCheckpointError> {
        let reference = Pose {
            rig: self.target.clone(),
            local: self.target_reference.to_vec(),
        };
        let bind = Skeleton {
            joints: self.target.clone(),
        }
        .bind_pose();
        let reference = reference.checkpoint();
        let target_reference = if reference == bind.checkpoint() {
            None
        } else {
            Some(reference)
        };
        let saved = RetargetBindingCheckpoint {
            version: 1,
            mapping: self
                .joints
                .iter()
                .map(|j| Mapping {
                    source: j.source,
                    target: j.target,
                    rotation: j.rotation_basis.to_array().map(f32::to_bits),
                    translation: j.translation_basis.to_array().map(f32::to_bits),
                    scale: j.translation_scale.to_bits(),
                    root_nonzero: j.root_basis_nonzero,
                })
                .collect(),
            target_reference,
            morphs: self.morphs.as_ref().map(|morphs| MorphCheckpoint {
                mappings: morphs
                    .mappings()
                    .iter()
                    .map(|mapping| MorphMapping {
                        source_node: mapping.source_node,
                        target_node: mapping.target_node,
                        source: mapping.source.iter().map(ToString::to_string).collect(),
                        target: mapping.target.iter().map(ToString::to_string).collect(),
                        scale: mapping.scale.to_bits(),
                        offset: mapping.offset.to_bits(),
                    })
                    .collect(),
                target_schema: morphs
                    .target_schema()
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            }),
        };
        saved.to_json(max_bytes)?;
        Ok(saved)
    }
}
impl RetargetBindingCheckpoint {
    /// # Errors
    /// Rejects unsupported versions and byte budgets.
    pub fn to_json(&self, max_bytes: usize) -> Result<String, AnimatorCheckpointError> {
        if self.version != 1 {
            return Err(AnimatorCheckpointError::State);
        }
        let text = serde_json::to_string(self)?;
        if text.len() > max_bytes {
            return Err(AnimatorCheckpointError::Capacity);
        }
        Ok(text)
    }
    /// File reads must also be bounded by the caller.
    /// # Errors
    /// Rejects oversized text before parsing, unknown fields and versions.
    pub fn from_json(text: &str, max_bytes: usize) -> Result<Self, AnimatorCheckpointError> {
        if text.len() > max_bytes {
            return Err(AnimatorCheckpointError::Capacity);
        }
        let saved: Self = serde_json::from_str(text)?;
        if saved.version != 1 {
            return Err(AnimatorCheckpointError::State);
        }
        Ok(saved)
    }
    /// Rebuild via native mapping/calibration validation and recompute the exact
    /// root-similarity coefficient pattern. Serialized flags are only compared.
    /// # Errors
    /// Rejects invalid mapping/reference, stale root flags, rigs and byte budgets.
    pub fn prepare(
        &self,
        source: &Skeleton,
        target: &Skeleton,
        max_bytes: usize,
    ) -> Result<RetargetBinding, AnimatorCheckpointError> {
        self.to_json(max_bytes)?;
        if self.mapping.is_empty() || self.mapping.len() > MAX_JOINTS {
            return Err(AnimatorCheckpointError::State);
        }
        let mapping = self
            .mapping
            .iter()
            .map(|m| {
                let source = source
                    .joints
                    .get(m.source)
                    .ok_or(AnimatorCheckpointError::State)?
                    .name
                    .clone();
                let target = target
                    .joints
                    .get(m.target)
                    .ok_or(AnimatorCheckpointError::State)?
                    .name
                    .clone();
                Ok(RetargetJoint {
                    source,
                    target,
                    rotation_basis: Quat::from_array(m.rotation.map(f32::from_bits)),
                    translation_basis: Quat::from_array(m.translation.map(f32::from_bits)),
                    translation_scale: f32::from_bits(m.scale),
                })
            })
            .collect::<Result<Vec<_>, AnimatorCheckpointError>>()?;
        let mut binding = RetargetBinding::new(source, target, &mapping)?;
        if let Some(reference) = &self.target_reference {
            binding = binding.with_target_reference_pose(&reference.prepare(target)?)?;
        }
        if let Some(morphs) = &self.morphs {
            let mappings = morphs
                .mappings
                .iter()
                .map(|mapping| RetargetMorphMapping {
                    source_node: mapping.source_node,
                    target_node: mapping.target_node,
                    source: mapping
                        .source
                        .iter()
                        .map(|name| Arc::from(name.as_str()))
                        .collect(),
                    target: mapping
                        .target
                        .iter()
                        .map(|name| Arc::from(name.as_str()))
                        .collect(),
                    scale: f32::from_bits(mapping.scale),
                    offset: f32::from_bits(mapping.offset),
                })
                .collect();
            let target_schema = morphs
                .target_schema
                .iter()
                .map(|name| Arc::from(name.as_str()))
                .collect();
            let morphs = RetargetMorphBinding::new(mappings, target_schema)?;
            binding = binding.with_morph_binding(morphs)?;
        }
        if binding
            .joints
            .iter()
            .zip(&self.mapping)
            .any(|(j, m)| j.root_basis_nonzero != m.root_nonzero)
        {
            return Err(AnimatorCheckpointError::State);
        }
        Ok(binding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Mat4, Vec3};
    fn rig(name: &str) -> Skeleton {
        Skeleton::new(vec![Joint {
            name: name.into(),
            parent: None,
            bind_local: Transform::IDENTITY,
            inverse_bind: Mat4::IDENTITY,
        }])
        .unwrap()
    }
    #[test]
    fn actual_mapping_and_calibrated_reference_survive_fresh_rigs_exactly() {
        for calibrated in [false, true] {
            let source = rig("source");
            let target = rig("target");
            let basis = Quat::from_rotation_y(0.31);
            let mut binding = RetargetBinding::new(
                &source,
                &target,
                &[RetargetJoint {
                    source: "source".into(),
                    target: "target".into(),
                    rotation_basis: basis,
                    translation_basis: basis,
                    translation_scale: 0.731,
                }],
            )
            .unwrap();
            if calibrated {
                let mut reference = target.bind_pose();
                reference
                    .set_joint_rotation(0, Quat::from_rotation_z(0.27))
                    .unwrap();
                binding = binding.with_target_reference_pose(&reference).unwrap();
            }
            let saved = binding.checkpoint(65536).unwrap();
            let json = saved.to_json(65536).unwrap();
            let decoded = RetargetBindingCheckpoint::from_json(&json, 65536).unwrap();
            let restored = decoded
                .prepare(&rig("source"), &rig("target"), 65536)
                .unwrap();
            assert_eq!(
                restored.checkpoint(65536).unwrap().to_json(65536).unwrap(),
                json
            );
            for step in 0..120 {
                let mut pose = source.bind_pose();
                pose.set_joint_translation(0, Vec3::new(step as f32 * 0.01, -0.3, 0.7))
                    .unwrap();
                pose.set_joint_rotation(0, Quat::from_rotation_x(step as f32 * 0.007))
                    .unwrap();
                assert_eq!(
                    binding.apply_pose(&pose).unwrap(),
                    restored.apply_pose(&pose).unwrap()
                );
                assert_eq!(
                    binding.source_root_motion_axes(0, [true; 3]).is_ok(),
                    restored.source_root_motion_axes(0, [true; 3]).is_ok()
                );
            }
            if !calibrated {
                let path = crate::RootRigidPath::from_twists(
                    &[(
                        crate::RootRigidTwist {
                            linear: glam::DVec3::X,
                            angular: glam::DVec3::Y * 0.3,
                        },
                        0.17,
                    )],
                    16,
                )
                .unwrap();
                assert_eq!(
                    binding
                        .apply_root_path(&path, 0, [true; 3])
                        .unwrap()
                        .checkpoint_words(),
                    restored
                        .apply_root_path(&path, 0, [true; 3])
                        .unwrap()
                        .checkpoint_words()
                );
            }
            let mut corrupt = decoded.clone();
            corrupt.mapping[0].root_nonzero = Some([[false; 3]; 3]);
            assert!(corrupt.prepare(&source, &target, 65536).is_err());
            let mut corrupt = decoded.clone();
            corrupt.mapping[0].target = 99;
            assert!(corrupt.prepare(&source, &target, 65536).is_err());
            assert!(RetargetBindingCheckpoint::from_json(&json, 1).is_err());
        }
    }

    #[test]
    fn morph_mapping_round_trips_through_checkpoint_and_legacy_documents_load() {
        let source = rig("source");
        let target = rig("target");
        let base = RetargetBinding::new(
            &source,
            &target,
            &[RetargetJoint {
                source: "source".into(),
                target: "target".into(),
                rotation_basis: Quat::IDENTITY,
                translation_basis: Quat::IDENTITY,
                translation_scale: 1.,
            }],
        )
        .unwrap();
        let legacy_json = base.checkpoint(65536).unwrap().to_json(65536).unwrap();
        assert!(!legacy_json.contains("morphs"));
        let legacy = RetargetBindingCheckpoint::from_json(&legacy_json, 65536).unwrap();
        let legacy_restored = legacy.prepare(&source, &target, 65536).unwrap();
        assert!(legacy_restored.morph_binding().is_none());
        assert_eq!(
            legacy_restored
                .checkpoint(65536)
                .unwrap()
                .to_json(65536)
                .unwrap(),
            legacy_json
        );
        let empty_morphs = RetargetBindingCheckpoint::from_json(
            &legacy_json.replace(
                "\"version\":1",
                "\"version\":1,\"morphs\":{\"mappings\":[],\"target_schema\":[]}",
            ),
            65536,
        )
        .unwrap();
        assert!(empty_morphs.prepare(&source, &target, 65536).is_err());

        let morphs = RetargetMorphBinding::new(
            vec![RetargetMorphMapping {
                source_node: 0,
                target_node: 1,
                source: vec![Arc::from("node1.weight0"), Arc::from("node1.weight1")],
                target: vec![Arc::from("node2.weight1"), Arc::from("node2.weight0")],
                scale: 2.5,
                offset: -0.25,
            }],
            vec![
                Arc::from("node2.weight1"),
                Arc::from("node2.weight0"),
                Arc::from("node2.weight2"),
            ],
        )
        .unwrap();
        let binding = base.with_morph_binding(morphs).unwrap();
        let saved = binding.checkpoint(65536).unwrap();
        let json = saved.to_json(65536).unwrap();
        assert!(json.contains("morphs"));
        let decoded = RetargetBindingCheckpoint::from_json(&json, 65536).unwrap();
        let restored = decoded.prepare(&source, &target, 65536).unwrap();
        assert_eq!(
            restored.checkpoint(65536).unwrap().to_json(65536).unwrap(),
            json
        );
        let mapping = &restored.morph_binding().unwrap().mappings()[0];
        assert_eq!(mapping.source_node, 0);
        assert_eq!(mapping.target_node, 1);
        assert_eq!(
            mapping.source,
            vec![Arc::from("node1.weight0"), Arc::from("node1.weight1")]
        );
        assert_eq!(
            mapping.target,
            vec![Arc::from("node2.weight1"), Arc::from("node2.weight0")]
        );
        assert_eq!(mapping.scale, 2.5);
        assert_eq!(mapping.offset, -0.25);
        // Target schema is canonicalized, not preserved in authored order.
        assert_eq!(
            restored.morph_binding().unwrap().target_schema(),
            &[
                Arc::from("node2.weight0"),
                Arc::from("node2.weight1"),
                Arc::from("node2.weight2"),
            ]
        );

        let mut corrupt: serde_json::Value = serde_json::from_str(&json).unwrap();
        corrupt["morphs"]["mappings"][0]["scale"] = f32::NAN.to_bits().into();
        let bad = RetargetBindingCheckpoint::from_json(&corrupt.to_string(), 65536).unwrap();
        assert!(bad.prepare(&source, &target, 65536).is_err());
        let mut corrupt: serde_json::Value = serde_json::from_str(&json).unwrap();
        corrupt["morphs"]["target_schema"] = serde_json::json!(["node2.unmapped"]);
        let bad = RetargetBindingCheckpoint::from_json(&corrupt.to_string(), 65536).unwrap();
        assert!(bad.prepare(&source, &target, 65536).is_err());
        let mut corrupt: serde_json::Value = serde_json::from_str(&json).unwrap();
        corrupt["morphs"]["mappings"] = serde_json::json!([]);
        let bad = RetargetBindingCheckpoint::from_json(&corrupt.to_string(), 65536).unwrap();
        assert!(bad.prepare(&source, &target, 65536).is_err());
        let mut corrupt: serde_json::Value = serde_json::from_str(&json).unwrap();
        corrupt["morphs"]["unknown"] = serde_json::json!(1);
        assert!(RetargetBindingCheckpoint::from_json(&corrupt.to_string(), 65536).is_err());
    }

    #[test]
    fn morph_binding_construction_rejects_empty_duplicate_and_nonfinite_channels() {
        let mapping = || RetargetMorphMapping {
            source_node: 0,
            target_node: 1,
            source: vec![Arc::from("node0.weight0")],
            target: vec![Arc::from("node1.weight0")],
            scale: 1.,
            offset: 0.,
        };
        assert!(RetargetMorphBinding::new(vec![], vec![Arc::from("node1.weight0")]).is_err());
        assert!(RetargetMorphBinding::new(vec![mapping()], vec![]).is_err());
        assert!(
            RetargetMorphBinding::new(
                vec![mapping()],
                vec![Arc::from("node1.weight0"), Arc::from("node1.weight0")]
            )
            .is_err()
        );
        assert!(RetargetMorphBinding::new(vec![mapping()], vec![Arc::from("other")]).is_err());
        assert!(
            RetargetMorphBinding::new(
                vec![
                    mapping(),
                    RetargetMorphMapping {
                        source_node: 2,
                        target_node: 3,
                        source: vec![Arc::from("node2.weight0")],
                        target: vec![Arc::from("node3.weight0")],
                        ..mapping()
                    },
                ],
                vec![Arc::from("node1.weight0"), Arc::from("node3.weight0")]
            )
            .is_ok()
        );
        assert!(
            RetargetMorphBinding::new(
                vec![
                    mapping(),
                    RetargetMorphMapping {
                        source_node: 2,
                        target_node: 3,
                        source: vec![Arc::from("node2.weight0")],
                        target: vec![Arc::from("node3.weight0")],
                        ..mapping()
                    },
                ],
                vec![Arc::from("node1.weight0")]
            )
            .is_err()
        );
        let mut duplicate_source = RetargetMorphMapping {
            source_node: 0,
            target_node: 3,
            source: vec![Arc::from("node0.weight0")],
            target: vec![Arc::from("node3.weight0")],
            ..mapping()
        };
        duplicate_source.scale = 1.;
        assert!(
            RetargetMorphBinding::new(
                vec![mapping(), duplicate_source],
                vec![Arc::from("node1.weight0"), Arc::from("node3.weight0")]
            )
            .is_err()
        );
        let mut nan = mapping();
        nan.scale = f32::NAN;
        assert!(RetargetMorphBinding::new(vec![nan], vec![Arc::from("node1.weight0")]).is_err());
        let mut bad_offset = mapping();
        bad_offset.offset = f32::INFINITY;
        assert!(
            RetargetMorphBinding::new(vec![bad_offset], vec![Arc::from("node1.weight0")]).is_err()
        );
        let target = rig("target");
        let source = rig("source");
        let base = RetargetBinding::new(
            &source,
            &target,
            &[RetargetJoint {
                source: "source".into(),
                target: "target".into(),
                rotation_basis: Quat::IDENTITY,
                translation_basis: Quat::IDENTITY,
                translation_scale: 1.,
            }],
        )
        .unwrap();
        assert!(base.morph_binding().is_none());
    }
}
