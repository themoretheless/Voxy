//! Models that move: what each vertex hangs on, for drawing a pose without baking it.

use crate::ModelData;
use v2_math::Mat4;

/// A vertex counts them with 8 bits.
pub const MAX_BONES: usize = 256;

/// A node that carries vertices, and the way from where they are stored to its own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bone {
    pub node: usize,
    pub inverse_bind: Mat4,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoundVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Places in `BoundModel::bones`, 0 for those without a share.
    pub bones: [u8; 4],
    /// Their sum is 65535.
    pub weights: [u16; 4],
}

/// The vertices of `ModelData::baked`, part by part in the same order, before any pose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoundModel {
    pub bones: Vec<Bone>,
    pub parts: Vec<Vec<BoundVertex>>,
}

/// Shares in whole numbers. What rounding leaves over goes to the largest.
fn whole_shares(weights: [f32; 4]) -> [u16; 4] {
    let sum: f32 = weights.iter().sum();
    let mut out = weights.map(|w| (w / sum * 65535.0).round() as i32);
    let largest = (0..4).fold(0, |best, i| if out[i] > out[best] { i } else { best });
    out[largest] += 65535 - out.iter().sum::<i32>();
    out.map(|w| w as u16)
}

impl ModelData {
    /// Whether anything in the file can move a part of it.
    pub fn is_animated(&self) -> bool {
        !self.nodes.is_empty() && !(self.skins.is_empty() && self.animations.is_empty())
    }

    /// The nodes that the meshes hang on: the joints of their skins and, for a mesh without one,
    /// the node itself.
    fn bones(&self) -> Result<(Vec<Bone>, Vec<Vec<u8>>), String> {
        let mut bones: Vec<Bone> = Vec::new();
        let mut add = |bone: Bone| {
            let known = bones.iter().position(|b| *b == bone);
            known.unwrap_or_else(|| {
                bones.push(bone);
                bones.len() - 1
            })
        };
        let mut of_nodes = Vec::with_capacity(self.nodes.len());
        for (node, from) in self.nodes.iter().enumerate() {
            let parts = &self.parts[from.parts.clone()];
            let mut own: Vec<usize> = Vec::new();
            if let Some(skin) = from.skin.map(|skin| &self.skins[skin])
                && parts.iter().any(|p| !p.mesh.joints.is_empty())
            {
                let joints = skin.joints.iter().zip(&skin.inverse_binds);
                let bone = |(&node, &inverse_bind)| Bone { node, inverse_bind };
                own.extend(joints.map(|joint| add(bone(joint))));
            }
            // The last one is for vertices without joints.
            if parts.iter().any(|p| p.mesh.joints.is_empty()) {
                own.push(add(Bone {
                    node,
                    inverse_bind: Mat4::IDENTITY,
                }));
            }
            of_nodes.push(own);
        }
        if bones.len() > MAX_BONES {
            return Err(format!("the meshes hang on more than {MAX_BONES} joints"));
        }
        let of_nodes = of_nodes.into_iter();
        let of_nodes = of_nodes.map(|own| own.into_iter().map(|b| b as u8).collect());
        Ok((bones, of_nodes.collect()))
    }

    pub fn bound(&self) -> Result<BoundModel, String> {
        let (bones, of_nodes) = self.bones()?;
        let mut materials = Vec::new();
        let mut parts: Vec<Vec<BoundVertex>> = Vec::new();
        for (node, own) in self.nodes.iter().zip(&of_nodes) {
            for part in &self.parts[node.parts.clone()] {
                let at = materials.iter().position(|m| *m == part.material);
                let at = at.unwrap_or_else(|| {
                    materials.push(part.material);
                    parts.push(Vec::new());
                    parts.len() - 1
                });
                let mesh = &part.mesh;
                for (i, &position) in mesh.positions.iter().enumerate() {
                    let mut vertex = BoundVertex {
                        position,
                        normal: mesh.normals.get(i).copied().unwrap_or_default(),
                        bones: [own.last().copied().unwrap_or_default(), 0, 0, 0],
                        weights: [65535, 0, 0, 0],
                    };
                    if let (Some(joints), Some(weights)) = (mesh.joints.get(i), mesh.weights.get(i))
                    {
                        vertex.weights = whole_shares(*weights);
                        let bone = |k: usize| match vertex.weights[k] {
                            0 => 0,
                            _ => own[joints[k] as usize],
                        };
                        vertex.bones = std::array::from_fn(bone);
                    }
                    parts[at].push(vertex);
                }
            }
        }
        Ok(BoundModel { bones, parts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MeshData, ModelNode, ModelPart, Skin};
    use v2_math::{Quat, Vec3};

    fn node(parent: Option<usize>, at: Vec3) -> ModelNode {
        ModelNode {
            name: String::new(),
            parent,
            translation: at,
            rotation: Quat::from_rotation_z(0.3),
            scale: Vec3::ONE,
            parts: 0..0,
            skin: None,
        }
    }

    #[test]
    fn shares_of_a_vertex_always_add_up() {
        for i in 0..2000u32 {
            let w = [7, 131, 977, 13].map(|k| (i.wrapping_mul(k) % 101) as f32 + 0.01);
            let shares = whole_shares(w);
            assert_eq!(shares.iter().map(|&w| u32::from(w)).sum::<u32>(), 65535);
        }
        assert_eq!(whole_shares([1.0, 1.0, 1.0, 0.0]), [21845, 21845, 21845, 0]);
        assert_eq!(whole_shares([1.0; 4]), [16383, 16384, 16384, 16384]);
    }

    /// A pose of the bind places has to give the picture that a still model has.
    #[test]
    fn bound_vertices_meet_the_baked_ones() {
        let triangle = |z: f32| MeshData {
            positions: vec![[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            indices: vec![0, 1, 2],
            ..MeshData::default()
        };
        let skinned = MeshData {
            joints: vec![[0, 1, 9, 9], [1, 0, 0, 0], [1, 9, 9, 9]],
            weights: vec![
                [0.25, 0.75, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ],
            ..triangle(0.0)
        };
        let part = |mesh| ModelPart { mesh, material: 0 };
        let mut model = ModelData {
            nodes: vec![
                node(None, Vec3::X),
                node(Some(0), Vec3::Y),
                node(Some(1), Vec3::Z),
                node(None, Vec3::ZERO),
            ],
            parts: vec![part(triangle(2.0)), part(skinned)],
            skins: vec![Skin {
                joints: vec![1, 0],
                inverse_binds: vec![Mat4::from_translation(Vec3::X), Mat4::IDENTITY],
            }],
            ..ModelData::default()
        };
        model.nodes[2].parts = 0..1;
        model.nodes[3].parts = 1..2;
        model.nodes[3].skin = Some(0);
        let bound = model.bound().unwrap();
        assert_eq!(bound.bones.len(), 3);
        let world = model.world();
        let baked = model.baked();
        assert_eq!(bound.parts.len(), baked.len());
        for (part, baked) in bound.parts.iter().zip(&baked) {
            assert_eq!(part.len(), baked.mesh.positions.len());
            for (vertex, at) in part.iter().zip(&baked.mesh.positions) {
                let mut sum = Vec3::ZERO;
                for (&bone, &weight) in vertex.bones.iter().zip(&vertex.weights) {
                    let bone = bound.bones[bone as usize];
                    let place = world[bone.node] * bone.inverse_bind;
                    let share = f32::from(weight) / 65535.0;
                    sum += place.transform_point(vertex.position.into()) * share;
                }
                assert!((sum - Vec3::from(*at)).length() < 1e-4, "{sum:?} {at:?}");
            }
        }
    }
}
