//! Shared CPU morph evaluation helper used by the WebGL fallback.
//!
//! Kept independent of wasm bindings so host tests can exercise the exact
//! `ModelAsset::scene_meshes_frame` + material-coordinate path used in browsers.
use voxy_model::{ModelAsset, ModelGeometry};
use voxy_render::SceneMesh;

/// Evaluates one model frame through CPU morph + skinning and returns meshes in
/// primitive order. Skinned outputs receive material coordinates from the
/// undeformed base mesh, matching the shared skinning instance path.
///
/// # Errors
/// Rejects incompatible frames, overflowing deformation or mismatched primitives.
pub(crate) fn bake_cpu_morph(
    model: &ModelAsset,
    frame: &voxy_animation::AnimatorFrame,
) -> Result<Vec<SceneMesh>, String> {
    let meshes = model
        .scene_meshes_frame(frame)
        .map_err(|failure| failure.to_string())?;
    if meshes.len() != model.primitives.len() {
        return Err("morph CPU geometry primitive count mismatch".into());
    }
    meshes
        .into_iter()
        .enumerate()
        .map(|(index, mesh)| match &model.primitives[index].geometry {
            ModelGeometry::Skinned(base) => mesh
                .with_material_coordinates(base.vertices().iter().map(|v| v.position).collect())
                .map_err(|failure| failure.to_string()),
            ModelGeometry::Static(_) => Ok(mesh),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use serde_json::{Value, json};
    use voxy_model::ModelLimits;

    struct BufferBuilder {
        bytes: Vec<u8>,
        views: Vec<Value>,
        accessors: Vec<Value>,
    }

    impl BufferBuilder {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                views: Vec::new(),
                accessors: Vec::new(),
            }
        }

        fn view(&mut self, offset: usize, length: usize) -> usize {
            self.views.push(json!({
                "buffer": 0, "byteOffset": offset, "byteLength": length,
            }));
            self.views.len() - 1
        }

        fn f32(&mut self, values: &[f32], kind: &str, minmax: Option<(Value, Value)>) -> usize {
            while !self.bytes.len().is_multiple_of(4) {
                self.bytes.push(0);
            }
            let offset = self.bytes.len();
            for value in values {
                self.bytes.extend(value.to_le_bytes());
            }
            let view = self.view(offset, self.bytes.len() - offset);
            let width = match kind {
                "VEC3" => 3,
                "VEC4" => 4,
                _ => 1,
            };
            let count = values.len() / width;
            let mut accessor = json!({
                "bufferView": view, "componentType": 5126, "count": count, "type": kind,
            });
            if let Some((min, max)) = minmax {
                accessor["min"] = min;
                accessor["max"] = max;
            }
            self.accessors.push(accessor);
            self.accessors.len() - 1
        }

        fn u16(&mut self, values: &[u16], kind: &str) -> usize {
            while !self.bytes.len().is_multiple_of(2) {
                self.bytes.push(0);
            }
            let offset = self.bytes.len();
            for value in values {
                self.bytes.extend(value.to_le_bytes());
            }
            let view = self.view(offset, self.bytes.len() - offset);
            let count = values.len() / if kind == "VEC4" { 4 } else { 1 };
            self.accessors.push(json!({
                "bufferView": view, "componentType": 5123, "count": count, "type": kind,
            }));
            self.accessors.len() - 1
        }
    }

    fn vec3_minmax(values: &[f32]) -> (Value, Value) {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for chunk in values.chunks_exact(3) {
            for axis in 0..3 {
                min[axis] = min[axis].min(chunk[axis]);
                max[axis] = max[axis].max(chunk[axis]);
            }
        }
        (json!(min), json!(max))
    }

    /// Two mesh nodes: a morphing red skinned triangle and a non-morph green
    /// rigid triangle. The root joint rotates 90 degrees and translates +Y while
    /// the morph weight channel runs from 0 to 1.
    fn mixed_skinned_morph_fixture() -> (Vec<u8>, Vec<u8>) {
        let base0 = [0.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let base1 = [2.0_f32, 0.0, 0.0, 3.0, 0.0, 0.0, 2.0, 1.0, 0.0];
        let delta0 = [1.0_f32, 0.0, 0.0, 0.0, -0.5, 0.0, 0.0, 1.0, 0.0];
        let normal_delta = [0.0_f32, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0];
        let normals = [1.0_f32, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let joints = [0_u16; 12];
        let weights = [
            1.0_f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0,
        ];

        let mut builder = BufferBuilder::new();
        let position0 = builder.f32(&base0, "VEC3", Some(vec3_minmax(&base0)));
        let normal0 = builder.f32(&normals, "VEC3", None);
        let joint0 = builder.u16(&joints, "VEC4");
        let weight0 = builder.f32(&weights, "VEC4", None);
        let indices = builder.u16(&[0, 1, 2], "SCALAR");
        let target_position = builder.f32(&delta0, "VEC3", Some(vec3_minmax(&delta0)));
        let target_normal = builder.f32(&normal_delta, "VEC3", None);
        let position1 = builder.f32(&base1, "VEC3", Some(vec3_minmax(&base1)));
        let normal1 = builder.f32(&normals, "VEC3", None);
        let input = builder.f32(&[0.0, 1.0], "SCALAR", Some((json!([0.0]), json!([1.0]))));
        let translation = builder.f32(&[0.0, 0.0, 0.0, 0.0, 1.0, 0.0], "VEC3", None);
        let rotation = builder.f32(
            &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.707_106_77, 0.707_106_77],
            "VEC4",
            None,
        );
        let morph_weights = builder.f32(&[0.0, 1.0], "SCALAR", None);

        let document = json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [
                {"name": "root", "children": [1, 2]},
                {"name": "Face", "mesh": 0, "skin": 0},
                {"name": "Rigid", "mesh": 1},
            ],
            "skins": [{"joints": [0]}],
            "meshes": [{
                "weights": [0.0],
                "primitives": [
                    {
                        "attributes": {
                            "POSITION": position0, "NORMAL": normal0,
                            "JOINTS_0": joint0, "WEIGHTS_0": weight0,
                        },
                        "indices": indices,
                        "targets": [{"POSITION": target_position, "NORMAL": target_normal}],
                        "material": 0,
                    },
                ],
            }, {
                "primitives": [{
                    "attributes": {"POSITION": position1, "NORMAL": normal1},
                    "indices": indices,
                    "material": 1,
                }],
            }],
            "materials": [
                {"pbrMetallicRoughness": {"baseColorFactor": [1.0, 0.0, 0.0, 1.0]}},
                {"pbrMetallicRoughness": {"baseColorFactor": [0.0, 1.0, 0.0, 1.0]}},
            ],
            "animations": [{
                "name": "move",
                "samplers": [
                    {"input": input, "output": translation, "interpolation": "LINEAR"},
                    {"input": input, "output": rotation, "interpolation": "LINEAR"},
                    {"input": input, "output": morph_weights, "interpolation": "LINEAR"},
                ],
                "channels": [
                    {"sampler": 0, "target": {"node": 0, "path": "translation"}},
                    {"sampler": 1, "target": {"node": 0, "path": "rotation"}},
                    {"sampler": 2, "target": {"node": 1, "path": "weights"}},
                ],
            }],
            "buffers": [{"byteLength": builder.bytes.len(), "uri": "buffer.bin"}],
            "bufferViews": builder.views,
            "accessors": builder.accessors,
        });
        (serde_json::to_vec(&document).unwrap(), builder.bytes)
    }

    fn positions(mesh: &SceneMesh) -> Vec<[f32; 3]> {
        mesh.vertices()
            .iter()
            .map(|vertex| vertex.position)
            .collect()
    }

    fn assert_positions(actual: &[[f32; 3]], expected: &[[f32; 3]], tolerance: f32) {
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in actual.iter().zip(expected) {
            assert!(
                Vec3::from_array(*actual).distance(Vec3::from_array(*expected)) < tolerance,
                "{actual:?} != {expected:?}"
            );
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one test covers mixed primitives, morph/skin order, normals, colors, override and blending"
    )]
    fn cpu_morph_evaluates_weights_normals_skinning_colors_and_material_coordinates() {
        let (json, bytes) = mixed_skinned_morph_fixture();
        let model = ModelAsset::parse_animated(&json, &[&bytes], ModelLimits::default()).unwrap();
        assert!(model.has_morph());
        assert_eq!(model.primitives.len(), 2);
        assert_eq!(model.morph_primitive_count(), 1);
        assert!(model.morph_source(0).unwrap().is_some());
        assert!(model.morph_source(1).unwrap().is_none());

        let base0 = [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let base1 = [[2.0_f32, 0.0, 0.0], [3.0, 0.0, 0.0], [2.0, 1.0, 0.0]];
        let delta0 = [[1.0_f32, 0.0, 0.0], [0.0, -0.5, 0.0], [0.0, 1.0, 0.0]];

        // Bind frame: identity palette and morph weight 0 leave base geometry,
        // preserve per-primitive colors and attach undeformed material coords.
        let frame0 = model.sample_frame_phase(Some(0), 0.0).unwrap();
        let meshes0 = bake_cpu_morph(&model, &frame0).unwrap();
        assert_eq!(meshes0.len(), 2);
        assert_eq!(meshes0[0].vertices()[0].color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(meshes0[1].vertices()[0].color, [0.0, 1.0, 0.0, 1.0]);
        assert_positions(&positions(&meshes0[0]), &base0, 1e-6);
        assert_positions(&positions(&meshes0[1]), &base1, 1e-6);
        assert_eq!(
            meshes0[0].explicit_material_coordinates(),
            Some(base0.as_slice())
        );
        assert_eq!(
            meshes0[1].explicit_material_coordinates(),
            Some(base1.as_slice())
        );

        // Phase 1: 90-degree root rotation + +Y translation after morph weight 1.
        let frame1 = model.sample_frame_phase(Some(0), 1.0).unwrap();
        let palette = frame1.skin_matrices[0];
        let expected0: Vec<[f32; 3]> = base0
            .into_iter()
            .zip(delta0)
            .map(|(base, delta)| {
                palette
                    .transform_point3(Vec3::from_array(base) + Vec3::from_array(delta))
                    .to_array()
            })
            .collect();
        let expected1: Vec<[f32; 3]> = base1
            .into_iter()
            .map(|base| palette.transform_point3(Vec3::from_array(base)).to_array())
            .collect();
        let meshes1 = bake_cpu_morph(&model, &frame1).unwrap();
        assert_positions(&positions(&meshes1[0]), &expected0, 2e-5);
        assert_positions(&positions(&meshes1[1]), &expected1, 2e-5);
        assert_eq!(meshes1[0].vertices()[0].color, [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(meshes1[1].vertices()[0].color, [0.0, 1.0, 0.0, 1.0]);
        // Morph normal deltas are applied, then skinned and normalized.
        let normal = meshes1[0].authored_normals().unwrap()[0];
        assert!(
            (Vec3::from_array(normal).length() - 1.0).abs() < 1e-5,
            "normal {normal:?}"
        );
        let base_normal = meshes0[0].authored_normals().unwrap()[0];
        assert!(Vec3::from_array(normal).distance(Vec3::from_array(base_normal)) > 1e-3);
        // Material coordinates remain the undeformed base positions.
        assert_eq!(
            meshes1[0].explicit_material_coordinates(),
            Some(base0.as_slice())
        );
        assert_eq!(
            meshes1[1].explicit_material_coordinates(),
            Some(base1.as_slice())
        );
        // Non-morph sibling is unchanged in local shape; only the pose moved it.
        let local1: Vec<[f32; 3]> = positions(&meshes1[1])
            .into_iter()
            .map(|point| {
                palette
                    .inverse()
                    .transform_point3(Vec3::from_array(point))
                    .to_array()
            })
            .collect();
        assert_positions(&local1, &base1, 2e-5);

        // Explicit morph-weight override (same update path as ModelAnimation::morph_weights).
        let mut overridden = frame0.clone();
        let node = model.morph_nodes()[0].source_node;
        model
            .set_frame_morph_weights(&mut overridden, node, &[1.0])
            .unwrap();
        let meshes2 = bake_cpu_morph(&model, &overridden).unwrap();
        let morphed: Vec<[f32; 3]> = base0
            .into_iter()
            .zip(delta0)
            .map(|(base, delta)| (Vec3::from_array(base) + Vec3::from_array(delta)).to_array())
            .collect();
        assert_positions(&positions(&meshes2[0]), &morphed, 1e-6);
        assert_positions(&positions(&meshes2[1]), &base1, 1e-6);

        // Mid-transition sample: root rotation/translation and weight blend 0.5.
        let frame_half = model.sample_frame_phase(Some(0), 0.5).unwrap();
        let palette_half = frame_half.skin_matrices[0];
        let weight_half = model.frame_weights(&frame_half).unwrap()[0][0];
        assert!((weight_half - 0.5).abs() < 1e-5, "weight {weight_half}");
        let meshes_half = bake_cpu_morph(&model, &frame_half).unwrap();
        let expected_half: Vec<[f32; 3]> = base0
            .into_iter()
            .zip(delta0)
            .map(|(base, delta)| {
                let morphed = Vec3::from_array(base) + Vec3::from_array(delta) * weight_half;
                palette_half.transform_point3(morphed).to_array()
            })
            .collect();
        assert_positions(&positions(&meshes_half[0]), &expected_half, 2e-5);
        let expected_half1: Vec<[f32; 3]> = base1
            .into_iter()
            .map(|base| {
                palette_half
                    .transform_point3(Vec3::from_array(base))
                    .to_array()
            })
            .collect();
        assert_positions(&positions(&meshes_half[1]), &expected_half1, 2e-5);
    }

    #[test]
    fn cpu_morph_rejects_mismatched_frame_properties() {
        let (json, bytes) = mixed_skinned_morph_fixture();
        let model = ModelAsset::parse_animated(&json, &[&bytes], ModelLimits::default()).unwrap();
        let mut frame = model.sample_frame_phase(Some(0), 0.5).unwrap();
        frame.properties = Default::default();
        assert!(bake_cpu_morph(&model, &frame).is_err());
    }
}
