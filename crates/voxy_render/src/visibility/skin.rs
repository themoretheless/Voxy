//! Compact current-pose bounds. Nonnegative UNORM skin weights sum to one,
//! so a box containing every influenced joint's result also contains the
//! blended vertex. Computing this domain never reads the GPU vertex buffer.
use super::SceneBounds;
use crate::{SkinnedMesh, SkinnedMorphMesh};
use glam::{DVec3, Mat4, Vec3};

#[derive(Debug)]
pub struct SkinEnvelope {
    joints: Box<[(usize, SceneBounds)]>,
    deltas: Box<[Vec3]>,
}

impl SkinEnvelope {
    /// CPU storage used by the optional per-primitive visibility data.
    #[must_use]
    pub fn allocation_bytes(&self) -> u64 {
        (std::mem::size_of::<Self>()
            + std::mem::size_of_val(self.joints.as_ref())
            + std::mem::size_of_val(self.deltas.as_ref())) as u64
    }

    /// Bind-domain influences, suitable for both CPU and GPU deformation.
    #[must_use]
    pub fn from_mesh(mesh: &SkinnedMesh) -> Self {
        Self::new(mesh, None)
    }

    #[must_use]
    pub fn from_morph(morph: &SkinnedMorphMesh) -> Self {
        Self::new(morph.mesh(), Some(morph))
    }

    pub(crate) fn new(mesh: &SkinnedMesh, morph: Option<&SkinnedMorphMesh>) -> Self {
        Self::build(mesh, morph, mesh.vertices().iter())
    }

    /// Restrict the bind domain to a draw from this mesh's validated index buffer.
    pub(crate) fn part(mesh: &SkinnedMesh, range: std::ops::Range<u32>) -> Self {
        let indices = &mesh.indices()[range.start as usize..range.end as usize];
        Self::build(
            mesh,
            None,
            indices.iter().map(|&i| &mesh.vertices()[i as usize]),
        )
    }

    fn build<'a>(
        mesh: &SkinnedMesh,
        morph: Option<&SkinnedMorphMesh>,
        vertices: impl Iterator<Item = &'a crate::SkinnedVertex>,
    ) -> Self {
        let mut boxes = vec![
            SceneBounds {
                min: Vec3::INFINITY,
                max: Vec3::NEG_INFINITY
            };
            usize::from(mesh.joint_count())
        ];
        for v in vertices {
            let p = Vec3::from(v.position);
            for (joint, weight) in v.joints.into_iter().zip(v.weights) {
                if weight != 0 {
                    let b = &mut boxes[usize::from(joint)];
                    b.min = b.min.min(p);
                    b.max = b.max.max(p);
                }
            }
        }
        let joints = boxes
            .into_iter()
            .enumerate()
            .filter(|(_, b)| b.min.is_finite())
            .collect();
        let deltas = morph
            .into_iter()
            .flat_map(SkinnedMorphMesh::targets)
            .map(|t| {
                t.positions
                    .iter()
                    .flatten()
                    .fold(Vec3::ZERO, |max, &p| max.max(Vec3::from(p).abs()))
            })
            .collect();
        Self { joints, deltas }
    }

    /// Fail open on an incomplete pose or non-finite deformation.
    #[must_use]
    pub fn posed(&self, joints: &[Mat4], weights: &[f32]) -> Option<SceneBounds> {
        if self.deltas.len() != weights.len() || !weights.iter().all(|w| w.is_finite()) {
            return None;
        }
        let mut morph = DVec3::ZERO;
        for (delta, &w) in self.deltas.iter().zip(weights) {
            morph += delta.as_dvec3() * f64::from(w.abs());
        }
        let mut min = DVec3::INFINITY;
        let mut max = DVec3::NEG_INFINITY;
        for &(i, b) in &self.joints {
            let (lo, hi) = b.transformed_domain(*joints.get(i)?, morph)?;
            min = min.min(lo);
            max = max.max(hi);
        }
        let (min, max) = (min.as_vec3(), max.as_vec3());
        (min.is_finite() && max.is_finite()).then_some(SceneBounds { min, max })
    }
}

impl SceneBounds {
    /// Local box after a rigid or affine mesh deformation, including a
    /// roundoff margin for f32 vertex transforms with cancellation.
    #[must_use]
    pub fn transformed(self, model: Mat4) -> Option<Self> {
        let (lo, hi) = self.transformed_domain(model, DVec3::ZERO)?;
        let (min, max) = (lo.as_vec3(), hi.as_vec3());
        (min.is_finite() && max.is_finite()).then_some(Self { min, max })
    }

    fn transformed_domain(self, model: Mat4, morph: DVec3) -> Option<(DVec3, DVec3)> {
        if !model.is_finite()
            || !self.min.is_finite()
            || !self.max.is_finite()
            || self.min.cmpgt(self.max).any()
            || !morph.is_finite()
            || model.row(3) != glam::Vec4::W
        {
            return None;
        }
        let m = model.as_dmat4();
        let axes = glam::DMat3::from_mat4(m);
        let a = self.min.as_dvec3();
        let b = self.max.as_dvec3();
        let centre = axes * ((b + a) * 0.5) + m.w_axis.truncate();
        let half = axes.abs() * ((b - a) * 0.5 + morph);
        let magnitude = axes.abs() * (a.abs().max(b.abs()) + morph) + m.w_axis.truncate().abs();
        if magnitude.max_element() > f64::from(f32::MAX) * 0.5 {
            return None;
        }
        let guard = magnitude.max(DVec3::ONE) * (64. * f64::from(f32::EPSILON));
        Some((centre - half - guard, centre + half + guard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SkinnedMorphTarget, SkinnedVertex};
    use std::sync::Arc;

    #[test]
    fn envelope_includes_negative_morph_palette_and_overlapping_joints() {
        let vertex = |x, weights| SkinnedVertex {
            position: [x, 1., 0.],
            normal: [0.; 3],
            uv: [0.; 2],
            joints: [0, 1, 0, 0],
            weights,
        };
        let mesh = Arc::new(
            SkinnedMesh::new(
                vec![
                    vertex(-2., [65535, 0, 0, 0]),
                    vertex(0., [27000, 38535, 0, 0]),
                    vertex(1., [0, 65535, 0, 0]),
                ],
                vec![0, 1, 2],
                2,
            )
            .unwrap(),
        );
        let morph = SkinnedMorphMesh::new(
            mesh.clone(),
            vec![SkinnedMorphTarget {
                positions: Some(vec![[0., 0., 0.], [0., 0., 3.], [1., 0., 0.]]),
                normals: None,
            }],
            3,
        )
        .unwrap();
        let envelope = SkinEnvelope::new(&mesh, Some(&morph));
        let joints = [
            Mat4::from_translation(Vec3::X * -4.),
            Mat4::from_translation(Vec3::Y * 7.) * Mat4::from_rotation_y(0.8),
        ];
        assert!(envelope.posed(&joints, &[]).is_none());
        assert!(envelope.posed(&joints[..1], &[1.]).is_none());
        assert!(envelope.posed(&joints, &[f32::NAN]).is_none());
        let mut projective = joints;
        projective[0].x_axis.w = 0.125;
        assert!(envelope.posed(&projective, &[1.]).is_none());
        for weight in [-2., 0., 0.1, 1.4] {
            let b = envelope.posed(&joints, &[weight]).unwrap();
            for v in morph.evaluate(&[weight]).unwrap().vertices() {
                let mut p = Vec3::ZERO;
                for (j, w) in v.joints.into_iter().zip(v.weights) {
                    let q = joints[usize::from(j)].transform_point3(Vec3::from(v.position));
                    p += q * (f32::from(w) / 65535.);
                }
                assert!(p.cmpge(b.min).all() && p.cmple(b.max).all());
            }
        }
    }
}
