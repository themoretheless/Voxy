//! Pose-specific quality bounds over one immutable skeletal vertex domain.
use std::sync::Arc;

use glam::{Mat4, Vec3};

use crate::{
    CertifiedLodError, CertifiedLodIndexSet, CertifiedLodSubdivisionVariant, CertifiedLodVariant,
    CertifiedMorphTarget, LodError, LodLevel, LodPolicy, LodSurface, SceneCamera, SceneError,
    SceneMesh, SceneVertex, SkinnedMesh, SkinnedMeshError, SkinnedMorphMesh, SkinnedMorphTarget,
    SkinnedUploadError, certify_lod_error,
};

mod checkpoint;
pub use checkpoint::{SkinnedLodCheckpoint, SkinnedLodCheckpointError, SkinnedLodCheckpointLimits};

#[derive(Debug)]
struct Source {
    mesh: Arc<SkinnedMesh>,
    variants: Box<[Variant]>,
    morph: Option<MorphSource>,
}
#[derive(Debug)]
struct MorphSource {
    targets: Box<[CertifiedMorphTarget]>,
    mesh: Arc<SkinnedMorphMesh>,
    bounds: Box<[f32]>,
}
#[derive(Debug)]
struct Variant {
    indices: Vec<u32>,
    witnesses: Witnesses,
}
#[derive(Debug)]
enum Witnesses {
    Whole(
        Vec<crate::LodTriangleWitness>,
        Vec<crate::LodTriangleWitness>,
    ),
    Subdivided(
        Vec<crate::LodSubdivisionWitness>,
        Vec<crate::LodSubdivisionWitness>,
    ),
}

/// Shared skeletal attributes and index variants. Witnesses are retained so
/// deformation can be verified against the exact candidate pose, not rest pose.
#[derive(Clone, Debug)]
pub struct SkinnedLodMesh(Arc<Source>);

/// Immutable pose and its verified world-space geometric error envelope.
/// Quality describes these exact CPU-skinned f32 positions. It is not an
/// all-animation bound, an attribute bound, or proof of GPU arithmetic identity.
#[derive(Debug)]
pub struct PreparedSkinnedLod {
    source: SkinnedLodMesh,
    joints: Box<[Mat4]>,
    model: Mat4,
    positions: Box<[[f32; 3]]>,
    levels: Box<[LodLevel]>,
    min: Vec3,
    max: Vec3,
    morphed: Option<SkinnedMesh>,
    weights: Box<[f32]>,
}

#[derive(Debug, thiserror::Error)]
#[error("skinned LOD error: {self:?}")]
pub enum SkinnedLodError {
    Certificate(CertifiedLodError),
    Skin(SkinnedUploadError),
    Morph(SkinnedMeshError),
    MorphWeightsRequired,
    MorphWeightOutOfBounds,
    MorphTargetMismatch,
}

impl SkinnedLodMesh {
    /// Validates complete bidirectional witnesses and monotonically decreasing
    /// index counts against the rest surface. One vertex/skin domain serves all
    /// levels. Preparation later re-verifies errors for each supplied pose.
    /// # Errors
    /// Rejects malformed variants or witnesses before publishing the source.
    pub fn new(
        mesh: Arc<SkinnedMesh>,
        variants: Vec<CertifiedLodVariant>,
    ) -> Result<Self, SkinnedLodError> {
        CertifiedLodIndexSet::new(
            mesh.vertices()
                .iter()
                .map(|vertex| vertex.position)
                .collect(),
            mesh.indices().to_vec(),
            variants
                .iter()
                .map(|variant| CertifiedLodVariant {
                    indices: variant.indices.clone(),
                    source_to_variant: variant.source_to_variant.clone(),
                    variant_to_source: variant.variant_to_source.clone(),
                })
                .collect(),
        )
        .map_err(SkinnedLodError::Certificate)?;
        Ok(Self(Arc::new(Source {
            mesh,
            variants: variants
                .into_iter()
                .map(|variant| Variant {
                    indices: variant.indices,
                    witnesses: Witnesses::Whole(
                        variant.source_to_variant,
                        variant.variant_to_source,
                    ),
                })
                .collect(),
            morph: None,
        })))
    }

    /// Retains complete subdivision coverage for pose-specific re-verification.
    /// # Errors
    /// Rejects invalid surfaces, counts, cells, depth or incomplete witnesses.
    pub fn new_subdivided(
        mesh: Arc<SkinnedMesh>,
        variants: Vec<CertifiedLodSubdivisionVariant>,
    ) -> Result<Self, SkinnedLodError> {
        CertifiedLodIndexSet::new_subdivided(
            mesh.vertices()
                .iter()
                .map(|vertex| vertex.position)
                .collect(),
            mesh.indices().to_vec(),
            variants
                .iter()
                .map(|variant| CertifiedLodSubdivisionVariant {
                    indices: variant.indices.clone(),
                    source_to_variant: variant.source_to_variant.clone(),
                    variant_to_source: variant.variant_to_source.clone(),
                })
                .collect(),
        )
        .map_err(SkinnedLodError::Certificate)?;
        Ok(Self(Arc::new(Source {
            mesh,
            variants: variants
                .into_iter()
                .map(|variant| Variant {
                    indices: variant.indices,
                    witnesses: Witnesses::Subdivided(
                        variant.source_to_variant,
                        variant.variant_to_source,
                    ),
                })
                .collect(),
            morph: None,
        })))
    }

    /// Retains whole-triangle coverage plus certified morph targets and their
    /// weight bounds. The target deltas are indexed by the same shared vertex
    /// domain as the base mesh; names form the schema checked by archive and
    /// animation consumers.
    /// # Errors
    /// Rejects malformed witnesses, morph streams/names/bounds or a mesh whose
    /// normals cannot support the supplied normal deltas.
    pub fn new_morph(
        mesh: Arc<SkinnedMesh>,
        variants: Vec<CertifiedLodVariant>,
        morph: Vec<CertifiedMorphTarget>,
    ) -> Result<Self, SkinnedLodError> {
        let positions: Vec<_> = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.position)
            .collect();
        crate::certified_lod::morph_whole_levels(&positions, mesh.indices(), &variants, &morph)
            .map_err(SkinnedLodError::Certificate)?;
        let variants = variants
            .into_iter()
            .map(|variant| Variant {
                indices: variant.indices,
                witnesses: Witnesses::Whole(variant.source_to_variant, variant.variant_to_source),
            })
            .collect();
        build_morph_source(mesh, variants, morph, None)
    }

    /// Retains complete subdivided coverage plus certified morph targets and
    /// their weight bounds. See [`Self::new_morph`].
    /// # Errors
    /// Rejects malformed subdivision witnesses, morph streams/names/bounds or a
    /// mesh whose normals cannot support the supplied normal deltas.
    pub fn new_subdivided_morph(
        mesh: Arc<SkinnedMesh>,
        variants: Vec<CertifiedLodSubdivisionVariant>,
        morph: Vec<CertifiedMorphTarget>,
    ) -> Result<Self, SkinnedLodError> {
        let positions: Vec<_> = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.position)
            .collect();
        crate::certified_lod::morph_subdivided_levels(
            &positions,
            mesh.indices(),
            &variants,
            &morph,
        )
        .map_err(SkinnedLodError::Certificate)?;
        let variants = variants
            .into_iter()
            .map(|variant| Variant {
                indices: variant.indices,
                witnesses: Witnesses::Subdivided(
                    variant.source_to_variant,
                    variant.variant_to_source,
                ),
            })
            .collect();
        build_morph_source(mesh, variants, morph, None)
    }

    /// Archive decoder path: reuses the verified model morph source instead of
    /// duplicating its delta streams, after the archive schema has been matched.
    pub(crate) fn from_archive_subdivided(
        mesh: Arc<SkinnedMesh>,
        variants: Vec<CertifiedLodSubdivisionVariant>,
        morph: Vec<CertifiedMorphTarget>,
        morph_mesh: Arc<SkinnedMorphMesh>,
    ) -> Result<Self, SkinnedLodError> {
        let positions: Vec<_> = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.position)
            .collect();
        crate::certified_lod::morph_subdivided_levels(
            &positions,
            mesh.indices(),
            &variants,
            &morph,
        )
        .map_err(SkinnedLodError::Certificate)?;
        let variants = variants
            .into_iter()
            .map(|variant| Variant {
                indices: variant.indices,
                witnesses: Witnesses::Subdivided(
                    variant.source_to_variant,
                    variant.variant_to_source,
                ),
            })
            .collect();
        build_morph_source(mesh, variants, morph, Some(morph_mesh))
    }

    #[must_use]
    pub fn mesh(&self) -> &SkinnedMesh {
        &self.0.mesh
    }
    /// Immutable mesh ownership for resource-graph checkpoint joins.
    #[must_use]
    pub fn source_mesh(&self) -> &Arc<SkinnedMesh> {
        &self.0.mesh
    }
    /// Resource-graph identity; equal proof/mesh data does not imply a shared source.
    #[must_use]
    pub fn shares_source_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Certified morph targets, or None for an ordinary non-morph LOD source.
    #[must_use]
    pub fn morph_targets(&self) -> Option<&[CertifiedMorphTarget]> {
        self.0.morph.as_ref().map(|morph| morph.targets.as_ref())
    }

    /// Certified per-target `|weight|` bounds in target order.
    #[must_use]
    pub fn morph_weight_bounds(&self) -> Option<&[f32]> {
        self.0.morph.as_ref().map(|morph| morph.bounds.as_ref())
    }

    /// True when this source carries exactly the supplied morph schema (names
    /// in target order) and the same delta bit patterns and base mesh as the
    /// model's immutable morph source.
    #[must_use]
    pub fn morph_matches(&self, morph: &SkinnedMorphMesh, names: &[std::sync::Arc<str>]) -> bool {
        let Some(source) = &self.0.morph else {
            return false;
        };
        let targets = morph.targets();
        source.targets.len() == targets.len()
            && source.targets.len() == names.len()
            && morph.mesh().vertices() == self.mesh().vertices()
            && morph.mesh().indices() == self.mesh().indices()
            && morph.mesh().joint_count() == self.mesh().joint_count()
            && source
                .targets
                .iter()
                .zip(targets)
                .zip(names)
                .all(|((certified, model), name)| {
                    certified.name == *name
                        && model.positions == certified.positions
                        && model.normals == certified.normals
                })
    }

    #[must_use]
    pub fn indices(&self, level: usize) -> Option<&[u32]> {
        if level == 0 {
            Some(self.mesh().indices())
        } else {
            self.0
                .variants
                .get(level - 1)
                .map(|variant| variant.indices.as_slice())
        }
    }

    /// Re-evaluates the same coverage witnesses on exact deformed positions.
    /// Work is linear in vertices and retained witnesses, without a new nearest
    /// surface search or copying skeletal attributes/index variants. A failed
    /// candidate does not mutate any prior prepared pose or source.
    /// # Errors
    /// Rejects palette mismatch, nonaffine/nonfinite transforms, overflowing
    /// positions, or a failed geometric certificate.
    pub fn prepare(
        &self,
        joints: &[Mat4],
        model: Mat4,
    ) -> Result<PreparedSkinnedLod, SkinnedLodError> {
        if self.0.morph.is_some() {
            return Err(SkinnedLodError::MorphWeightsRequired);
        }
        self.prepare_with_mesh(joints, model, Box::from([]), None)
    }

    /// Re-verifies the LOD certificate at one exact morph weight vector and pose.
    /// Weights are applied in local space before skinning, matching the CPU and
    /// GPU morph conventions. Any `|weight_j|` above the certified bound returns
    /// [`SkinnedLodError::MorphWeightOutOfBounds`]; callers must then fall back to
    /// the exact base mesh (LOD0) instead of rendering an uncertified level. A
    /// non-morph source accepts only an empty weight vector.
    /// # Errors
    /// Rejects target-count mismatches, nonfinite or out-of-bounds weights,
    /// overflowing morph/skin arithmetic and failed geometric certificates.
    pub fn prepare_morph(
        &self,
        joints: &[Mat4],
        model: Mat4,
        weights: &[f32],
    ) -> Result<PreparedSkinnedLod, SkinnedLodError> {
        let Some(morph) = &self.0.morph else {
            if weights.is_empty() {
                return self.prepare(joints, model);
            }
            return Err(SkinnedLodError::MorphTargetMismatch);
        };
        if weights.len() != morph.targets.len() || weights.iter().any(|weight| !weight.is_finite())
        {
            return Err(SkinnedLodError::MorphTargetMismatch);
        }
        if weights
            .iter()
            .zip(&morph.bounds)
            .any(|(weight, bound)| weight.abs() > *bound)
        {
            return Err(SkinnedLodError::MorphWeightOutOfBounds);
        }
        let morphed = morph
            .mesh
            .evaluate(weights)
            .map_err(SkinnedLodError::Morph)?;
        self.prepare_with_mesh(joints, model, weights.into(), Some(morphed))
    }

    fn prepare_with_mesh(
        &self,
        joints: &[Mat4],
        model: Mat4,
        weights: Box<[f32]>,
        morphed: Option<SkinnedMesh>,
    ) -> Result<PreparedSkinnedLod, SkinnedLodError> {
        let position_source = morphed.as_ref().unwrap_or_else(|| self.mesh());
        let positions = position_source
            .posed_positions(joints, model)
            .map_err(SkinnedLodError::Skin)?;
        let base = LodSurface {
            positions: &positions,
            indices: self.mesh().indices(),
        };
        let count = |indices: &[u32]| {
            u32::try_from(indices.len()).map_err(|_| {
                SkinnedLodError::Certificate(CertifiedLodError::Levels(LodError::InvalidLevels))
            })
        };
        let mut levels = vec![LodLevel {
            object_error: 0.0,
            index_count: count(self.mesh().indices())?,
        }];
        let mut error = 0.0_f64;
        for variant in &self.0.variants {
            let approximation = LodSurface {
                positions: &positions,
                indices: &variant.indices,
            };
            let measured = match &variant.witnesses {
                Witnesses::Whole(forward, reverse) => {
                    certify_lod_error(base, approximation, forward, reverse)
                }
                Witnesses::Subdivided(forward, reverse) => {
                    crate::certify_subdivided_lod_error(base, approximation, forward, reverse)
                }
            }
            .map_err(|error| SkinnedLodError::Certificate(CertifiedLodError::Certificate(error)))?;
            error = error.max(measured);
            levels.push(LodLevel {
                object_error: error,
                index_count: count(&variant.indices)?,
            });
        }
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for position in &positions {
            let point = Vec3::from_array(*position);
            min = min.min(point);
            max = max.max(point);
        }
        Ok(PreparedSkinnedLod {
            source: self.clone(),
            joints: joints.into(),
            model,
            positions: positions.into_boxed_slice(),
            levels: levels.into_boxed_slice(),
            min,
            max,
            morphed,
            weights,
        })
    }
}

fn build_morph_source(
    mesh: Arc<SkinnedMesh>,
    variants: Box<[Variant]>,
    targets: Vec<CertifiedMorphTarget>,
    prebuilt: Option<Arc<SkinnedMorphMesh>>,
) -> Result<SkinnedLodMesh, SkinnedLodError> {
    let bounds = targets.iter().map(|target| target.max_abs_weight).collect();
    let morph_mesh = if let Some(mesh) = prebuilt {
        mesh
    } else {
        let gpu_targets = targets
            .iter()
            .map(|target| SkinnedMorphTarget {
                positions: target.positions.clone(),
                normals: target.normals.clone(),
            })
            .collect();
        Arc::new(
            SkinnedMorphMesh::new(mesh.clone(), gpu_targets, usize::MAX)
                .map_err(SkinnedLodError::Morph)?,
        )
    };
    Ok(SkinnedLodMesh(Arc::new(Source {
        mesh,
        variants,
        morph: Some(MorphSource {
            targets: targets.into_boxed_slice(),
            mesh: morph_mesh,
            bounds,
        }),
    })))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::SceneProjection;

    pub(crate) fn source() -> SkinnedLodMesh {
        super::test_source()
    }

    #[test]
    fn subdivision_archive_binds_exact_source_and_recertifies_deformation() {
        let original = source();
        let positions: Vec<_> = original
            .mesh()
            .vertices()
            .iter()
            .map(|vertex| vertex.position)
            .collect();
        let base = original.indices(0).unwrap();
        let indices = original.indices(1).unwrap();
        let proof = crate::generate_subdivided_lod_witnesses(
            LodSurface {
                positions: &positions,
                indices: base,
            },
            LodSurface {
                positions: &positions,
                indices,
            },
            0,
            100,
        )
        .unwrap();
        let limits = crate::LodArchiveLimits {
            bytes: 4096,
            positions: 4,
            levels: 2,
            indices: 9,
            cells: 3,
        };
        let bytes = crate::encode_lod_archive(
            &positions,
            base,
            &[CertifiedLodSubdivisionVariant {
                indices: indices.to_vec(),
                source_to_variant: proof.source_to_approximation,
                variant_to_source: proof.approximation_to_source,
            }],
            limits,
        )
        .unwrap();
        let source =
            crate::decode_skinned_lod_archive(original.0.mesh.clone(), &bytes, limits).unwrap();
        let rest = source
            .prepare(&[Mat4::IDENTITY; 2], Mat4::IDENTITY)
            .unwrap();
        let deformed = source
            .prepare(
                &[Mat4::IDENTITY, Mat4::from_translation(Vec3::Z)],
                Mat4::IDENTITY,
            )
            .unwrap();
        assert!(rest.levels()[1].object_error < 1e-10);
        assert!(deformed.levels()[1].object_error >= 1.);
        assert_eq!(
            deformed.select_for_camera(camera(2.), [100, 100], POLICY, Some(1)),
            Ok(0)
        );
        let mut changed = original.mesh().vertices().to_vec();
        changed[0].position[0] = 0.;
        let changed = SkinnedMesh::new(changed, base.to_vec(), 2).unwrap();
        assert!(matches!(
            crate::decode_skinned_lod_archive(Arc::new(changed), &bytes, limits),
            Err(crate::SkinnedLodArchiveError::SourceMismatch)
        ));
        let changed_indices = SkinnedMesh::new(
            original.mesh().vertices().to_vec(),
            vec![0, 2, 1, 0, 1, 3],
            2,
        )
        .unwrap();
        assert!(matches!(
            crate::decode_skinned_lod_archive(Arc::new(changed_indices), &bytes, limits),
            Err(crate::SkinnedLodArchiveError::SourceMismatch)
        ));
        let mut truncated = bytes.clone();
        truncated.pop();
        assert!(
            crate::decode_skinned_lod_archive(original.0.mesh.clone(), &truncated, limits).is_err()
        );
        let mut tight = limits;
        tight.cells = 2;
        assert!(matches!(
            crate::decode_skinned_lod_archive(original.0.mesh.clone(), &bytes, tight),
            Err(crate::SkinnedLodArchiveError::Archive(
                crate::LodArchiveError::BudgetExceeded
            ))
        ));
        assert_eq!(source.indices(1).unwrap(), indices);
    }

    fn camera(span: f32) -> SceneCamera {
        SceneCamera {
            eye: Vec3::new(0., 0., 10.),
            target: Vec3::ZERO,
            up: Vec3::Y,
            projection: SceneProjection::Orthographic {
                left: -span / 2.,
                right: span / 2.,
                bottom: -span / 2.,
                top: span / 2.,
                near: 0.1,
                far: 100.,
            },
        }
    }
    const POLICY: LodPolicy = LodPolicy {
        target_pixels: 2.,
        hysteresis: 0.1,
    };

    #[test]
    fn deformation_recertifies_error_and_two_views_select_independently() {
        let source = source();
        let rest = source
            .prepare(&[Mat4::IDENTITY; 2], Mat4::IDENTITY)
            .unwrap();
        assert!(rest.levels()[1].object_error < 1e-10);
        assert_eq!(
            rest.select_for_camera(camera(2.), [100, 100], POLICY, None),
            Ok(1)
        );
        let joints = [Mat4::IDENTITY, Mat4::from_translation(Vec3::Z)];
        let deformed = source.prepare(&joints, Mat4::IDENTITY).unwrap();
        assert!(deformed.levels()[1].object_error >= 1.);
        assert!(deformed.levels()[1].object_error < 1.000001);
        assert_eq!(
            deformed.select_for_camera(camera(2.), [100, 100], POLICY, Some(1)),
            Ok(0)
        );
        assert_eq!(
            deformed.select_for_camera(camera(200.), [100, 100], POLICY, None),
            Ok(1)
        );
        assert!(std::ptr::eq(rest.source().mesh(), deformed.source().mesh()));
        assert!(std::ptr::eq(
            rest.source().indices(1).unwrap(),
            deformed.source().indices(1).unwrap()
        ));
        let scaled = source
            .prepare(&joints, Mat4::from_scale(Vec3::splat(3.)))
            .unwrap();
        assert!(scaled.levels()[1].object_error >= 3.);
        let baked = deformed.posed_scene_mesh(1, [1.; 4]).unwrap();
        assert_eq!(baked.indices(), &[0, 1, 2]);
        assert_eq!(baked.vertices()[3].position, [0., 0., 1.]);
        assert_eq!(deformed.joints(), &joints);
        assert_eq!(deformed.model(), Mat4::IDENTITY);
        let mut crossing = camera(2.);
        crossing.eye = Vec3::new(0., 0., 0.5);
        crossing.projection = SceneProjection::Perspective {
            vertical_fov: 1.,
            aspect: 1.,
            near: 0.1,
            far: 100.,
        };
        assert_eq!(
            deformed.select_for_camera(crossing, [100, 100], POLICY, None),
            Ok(0)
        );
        assert_eq!(
            deformed.select_for_camera(crossing, [100, 100], POLICY, Some(2)),
            Err(LodError::InvalidPreviousLevel)
        );
    }

    #[test]
    fn invalid_pose_or_witness_never_changes_last_good_snapshot() {
        let source = source();
        let mut joints = [Mat4::IDENTITY; 2];
        let valid = source.prepare(&joints, Mat4::IDENTITY).unwrap();
        joints[1] = Mat4::from_translation(Vec3::splat(100.));
        assert_eq!(valid.joints(), &[Mat4::IDENTITY; 2]);
        assert_eq!(valid.positions()[3], [0.; 3]);
        assert!(matches!(
            source.prepare(&[], Mat4::IDENTITY),
            Err(SkinnedLodError::Skin(
                SkinnedUploadError::JointCountMismatch
            ))
        ));
        let mut projective = Mat4::IDENTITY;
        projective.x_axis.w = 1.;
        assert!(matches!(
            source.prepare(&joints, projective),
            Err(SkinnedLodError::Skin(SkinnedUploadError::NonAffineMatrix))
        ));
        let overflow = [Mat4::from_scale(Vec3::splat(f32::MAX)); 2];
        assert!(
            source
                .prepare(&overflow, Mat4::from_scale(Vec3::splat(2.)))
                .is_err()
        );
        assert!(
            SkinnedLodMesh::new(
                source.0.mesh.clone(),
                vec![CertifiedLodVariant {
                    indices: vec![0, 1, 2],
                    source_to_variant: Vec::new(),
                    variant_to_source: Vec::new(),
                }]
            )
            .is_err()
        );
        assert_eq!(
            valid.select_for_camera(camera(2.), [100, 100], POLICY, None),
            Ok(1)
        );
        assert!(valid.posed_scene_mesh(2, [1.; 4]).is_err());
        assert!(valid.posed_scene_mesh(0, [f32::NAN; 4]).is_err());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn skeletal_gpu_lod_budget_shared_streams_and_topology_history() {
        use crate::SkinnedLodGpuError;
        use crate::skinned_lod_gpu::GpuSkinnedLod;
        let source = source();
        let (device, _) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let (foreign, _) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let layout = crate::skinned::create_skin_layout(&device);
        let pose = || {
            source
                .prepare(&[Mat4::IDENTITY; 2], Mat4::IDENTITY)
                .unwrap()
        };
        assert!(matches!(
            GpuSkinnedLod::upload(&device, &layout, pose(), 0, 0, 0),
            Err(SkinnedLodGpuError::BudgetExceeded { .. })
        ));
        let (mut gpu, mut lod) =
            GpuSkinnedLod::upload(&device, &layout, pose(), 0, 0, 4096).unwrap();
        let pinned = gpu.allocation_bytes();
        assert_eq!(lod.bytes, pinned);
        let vertex = gpu.vertex.clone();
        let palette = gpu.joint_buffer.clone();
        let object = gpu.object_buffer.clone();
        let base = gpu.index.clone();
        assert_eq!(lod.fallback(1).unwrap(), 0);
        assert!(matches!(
            lod.ensure(&foreign, 1, 4096),
            Err(SkinnedLodGpuError::ForeignDevice)
        ));
        assert!(matches!(
            lod.ensure(&device, 1, pinned + 11),
            Err(SkinnedLodGpuError::BudgetExceeded { .. })
        ));
        assert_eq!(lod.bytes, pinned);
        assert_eq!(lod.residency().resident_levels, 1);
        assert!(lod.ensure(&device, 1, pinned + 12).unwrap());
        assert!(!lod.ensure(&device, 1, 0).unwrap());
        assert_eq!(lod.bytes, pinned + 12);
        assert!(std::ptr::eq(
            lod.levels[0].as_ref().unwrap().mesh.vertices(),
            lod.levels[1].as_ref().unwrap().mesh.vertices()
        ));
        let mut motion = Some(crate::skinned_motion::ResidentSkinnedMotion {
            history: crate::SkinnedMotionHistory::new(source.mesh().clone()),
            joints: vec![Mat4::IDENTITY; 2],
            model: Mat4::IDENTITY,
        });
        assert!(motion.as_mut().unwrap().commit_presented());
        assert!(lod.bind(1, &mut gpu, &mut motion).unwrap());
        assert_eq!(gpu.index_count, 3);
        let prepared = motion
            .as_ref()
            .unwrap()
            .history
            .prepare(&[Mat4::IDENTITY; 2], Mat4::IDENTITY)
            .unwrap();
        assert!(!prepared.history_valid);
        assert_eq!(prepared.vertices.len(), 3);
        assert!(motion.as_mut().unwrap().commit_presented());
        assert!(!lod.bind(1, &mut gpu, &mut motion).unwrap());
        assert!(
            motion
                .as_ref()
                .unwrap()
                .history
                .prepare(&[Mat4::IDENTITY; 2], Mat4::IDENTITY)
                .unwrap()
                .history_valid
        );
        assert!(lod.evict(1).is_err()); // An active draw must first move to a finer level.
        lod.pose = source
            .prepare(
                &[Mat4::IDENTITY, Mat4::from_translation(Vec3::Z)],
                Mat4::IDENTITY,
            )
            .unwrap();
        let desired = lod
            .pose
            .select_for_camera(camera(2.), [100, 100], POLICY, Some(1))
            .unwrap();
        assert_eq!(desired, 0);
        assert!(lod.bind(desired, &mut gpu, &mut motion).unwrap());
        let prepared = motion
            .as_ref()
            .unwrap()
            .history
            .prepare(lod.pose.joints(), lod.pose.model())
            .unwrap();
        assert!(!prepared.history_valid);
        assert_eq!(prepared.vertices.len(), 6);
        assert!(lod.evict(1).unwrap());
        assert_eq!(lod.bytes, pinned);
        assert_eq!(gpu.index, base);
        assert_eq!(gpu.vertex, vertex);
        assert_eq!(gpu.joint_buffer, palette);
        assert_eq!(gpu.object_buffer, object);
        assert!(lod.evict(0).is_err());
        assert!(lod.ensure(&device, 2, 4096).is_err());
        assert!(
            GpuSkinnedLod::upload(&device, &layout, pose(), 0, pinned, pinned * 2 - 1).is_err()
        );
        assert_eq!(gpu.index, base);
    }

    fn morph_source() -> (SkinnedLodMesh, Vec<CertifiedMorphTarget>) {
        let positions = [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.], [0., 0., 0.5]];
        let mesh = SkinnedMesh::new(
            positions
                .into_iter()
                .enumerate()
                .map(|(index, position)| crate::SkinnedVertex {
                    position,
                    normal: [0., 0., 1.],
                    uv: [0.; 2],
                    joints: [u16::from(index == 3), 0, 0, 0],
                    weights: [u16::MAX, 0, 0, 0],
                })
                .collect(),
            vec![0, 1, 2, 0, 1, 3],
            2,
        )
        .unwrap();
        let targets = vec![CertifiedMorphTarget {
            name: Arc::from("node1.weight0"),
            positions: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [0., 0., 4.]]),
            normals: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [1., 0., 0.]]),
            max_abs_weight: 1.5,
        }];
        let source = LodSurface {
            positions: &positions,
            indices: &[0, 1, 2, 0, 1, 3],
        };
        let approximation = LodSurface {
            positions: &positions,
            indices: &[0, 1, 2],
        };
        let proof =
            crate::generate_subdivided_lod_witnesses(source, approximation, 0, 100).unwrap();
        let source = SkinnedLodMesh::new_subdivided_morph(
            Arc::new(mesh),
            vec![CertifiedLodSubdivisionVariant {
                indices: vec![0, 1, 2],
                source_to_variant: proof.source_to_approximation,
                variant_to_source: proof.approximation_to_source,
            }],
            targets.clone(),
        )
        .unwrap();
        (source, targets)
    }

    #[test]
    fn morph_lod_bakes_selected_level_with_morph_and_skinning() {
        let (source, _) = morph_source();
        let rest = source
            .prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[0.])
            .unwrap();
        assert_eq!(rest.weights(), &[0.0]);
        assert_eq!(rest.positions()[3], [0., 0., 0.5]);
        assert!(rest.levels()[1].object_error >= 0.5 && rest.levels()[1].object_error < 0.500_001);
        let rest_mesh = rest.posed_scene_mesh(1, [1.; 4]).unwrap();
        assert_eq!(rest_mesh.indices(), &[0, 1, 2]);
        assert_eq!(rest_mesh.vertices()[3].position, [0., 0., 0.5]);

        let morphed = source
            .prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[1.])
            .unwrap();
        assert_eq!(morphed.positions()[3], [0., 0., 4.5]);
        assert!(morphed.levels()[1].object_error >= 4.5);
        let selected = morphed.posed_scene_mesh(0, [1.; 4]).unwrap();
        assert_eq!(selected.vertices()[3].position, [0., 0., 4.5]);
        // The baked product carries the morphed normal, not the rest normal.
        let normal = Vec3::from_array(selected.authored_normals().unwrap()[3]);
        assert!(normal.abs_diff_eq(Vec3::new(1., 0., 1.).normalize(), 1e-6));
        let rest_normal = Vec3::from_array(rest_mesh.authored_normals().unwrap()[3]);
        assert!(rest_normal.abs_diff_eq(Vec3::new(0., 0., 1.), 1e-6));
        assert_eq!(morphed.weights(), &[1.0]);

        let joints = [Mat4::IDENTITY, Mat4::from_translation(Vec3::Z * 2.)];
        let skinned = source
            .prepare_morph(&joints, Mat4::IDENTITY, &[1.])
            .unwrap();
        assert_eq!(skinned.positions()[3], [0., 0., 6.5]);
        assert_eq!(skinned.positions()[0], [-1., -1., 0.]);
        assert_eq!(
            skinned.select_for_camera(camera(2.), [100, 100], POLICY, None),
            Ok(0)
        );
        assert_eq!(
            skinned.select_for_camera(camera(2000.), [100, 100], POLICY, None),
            Ok(1)
        );
        assert_eq!(
            skinned.posed_scene_mesh(1, [1.; 4]).unwrap().vertices()[3].position,
            [0., 0., 6.5]
        );
    }

    #[test]
    fn morph_lod_rejects_uncertified_weights_and_bad_sources() {
        let (source, _) = morph_source();
        assert!(matches!(
            source.prepare(&[Mat4::IDENTITY; 2], Mat4::IDENTITY),
            Err(SkinnedLodError::MorphWeightsRequired)
        ));
        assert!(
            source
                .prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[1.5])
                .is_ok()
        );
        assert!(matches!(
            source.prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[1.500_001]),
            Err(SkinnedLodError::MorphWeightOutOfBounds)
        ));
        assert!(matches!(
            source.prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[-1.6]),
            Err(SkinnedLodError::MorphWeightOutOfBounds)
        ));
        assert!(matches!(
            source.prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[f32::NAN]),
            Err(SkinnedLodError::MorphTargetMismatch)
        ));
        assert!(matches!(
            source.prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[]),
            Err(SkinnedLodError::MorphTargetMismatch)
        ));
        let plain = super::test_source();
        assert!(plain.morph_targets().is_none());
        let plain_prepare = plain.prepare(&[Mat4::IDENTITY; 2], Mat4::IDENTITY).unwrap();
        let plain_morph = plain
            .prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[])
            .unwrap();
        assert_eq!(plain_prepare.positions(), plain_morph.positions());
        assert!(plain_morph.weights().is_empty());
        assert!(matches!(
            plain.prepare_morph(&[Mat4::IDENTITY; 2], Mat4::IDENTITY, &[0.5]),
            Err(SkinnedLodError::MorphTargetMismatch)
        ));
        let modeled = SkinnedMorphMesh::new(
            source.source_mesh().clone(),
            vec![SkinnedMorphTarget {
                positions: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [0., 0., 4.]]),
                normals: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [1., 0., 0.]]),
            }],
            usize::MAX,
        )
        .unwrap();
        let name: Arc<str> = Arc::from("node1.weight0");
        assert!(source.morph_matches(&modeled, &[Arc::clone(&name)]));
        let wrong: Vec<Arc<str>> = vec![Arc::from("node1.weight1")];
        assert!(!source.morph_matches(&modeled, &wrong));
    }

    #[test]
    fn morph_lod_checkpoint_preserves_targets_bounds_and_prepared_pose() {
        let (source, targets) = morph_source();
        let limits = SkinnedLodCheckpointLimits::default();
        let checkpoint = source.checkpoint(limits).unwrap();
        let json = checkpoint.to_json(limits.max_bytes).unwrap();
        assert!(json.contains("node1.weight0"));
        let restored = SkinnedLodCheckpoint::from_json(&json, limits.max_bytes)
            .unwrap()
            .prepare_with_mesh(source.source_mesh().clone(), limits)
            .unwrap();
        assert_eq!(restored.morph_targets().unwrap(), targets.as_slice());
        assert_eq!(restored.morph_weight_bounds(), Some(&[1.5_f32][..]));
        let joints = [Mat4::IDENTITY, Mat4::from_translation(Vec3::Z * 2.)];
        let original = source
            .prepare_morph(&joints, Mat4::IDENTITY, &[1.0])
            .unwrap();
        let replay = restored
            .prepare_morph(&joints, Mat4::IDENTITY, &[1.0])
            .unwrap();
        assert_eq!(original.positions(), replay.positions());
        assert_eq!(original.levels(), replay.levels());
        assert_eq!(restored.checkpoint(limits).unwrap(), checkpoint);
        // Tampering a certified delta bit invalidates restoration.
        let tampered = json.replace("1082130432", "1084227584");
        assert_ne!(tampered, json);
        assert!(
            SkinnedLodCheckpoint::from_json(&tampered, limits.max_bytes)
                .and_then(
                    |checkpoint| checkpoint.prepare_with_mesh(source.source_mesh().clone(), limits)
                )
                .is_err()
        );
    }
}

impl PreparedSkinnedLod {
    #[must_use]
    pub fn source(&self) -> &SkinnedLodMesh {
        &self.source
    }
    #[must_use]
    pub fn joints(&self) -> &[Mat4] {
        &self.joints
    }
    #[must_use]
    pub fn model(&self) -> Mat4 {
        self.model
    }
    #[must_use]
    pub fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    #[must_use]
    pub fn levels(&self) -> &[LodLevel] {
        &self.levels
    }
    /// Morph weights certified by this prepared pose; empty for non-morph sources.
    #[must_use]
    pub fn weights(&self) -> &[f32] {
        &self.weights
    }

    /// Uses the shared camera/projection and hysteresis policy over the current
    /// deformed world domain. History belongs to the caller's instance and view;
    /// reset it when changing source. Near-plane crossing requires base geometry.
    /// # Errors
    /// Rejects invalid camera, viewport, policy or prior level.
    pub fn select_for_camera(
        &self,
        camera: SceneCamera,
        viewport: [u32; 2],
        policy: LodPolicy,
        previous: Option<usize>,
    ) -> Result<usize, LodError> {
        let bounds = camera.lod_bounds(Mat4::IDENTITY, self.min, self.max)?;
        policy.select_for_camera(&self.levels, camera, bounds, viewport, previous)
    }

    /// Explicit CPU-baked selected geometry with shared vertex indexing. Use an
    /// identity scene transform: positions already include the model transform.
    /// # Errors
    /// Rejects invalid level or color. Does not publish GPU resources or history.
    pub fn posed_scene_mesh(&self, level: usize, color: [f32; 4]) -> Result<SceneMesh, SceneError> {
        let indices = self
            .source
            .indices(level)
            .ok_or(SceneError::InvalidGeometry)?;
        let normal_source = self.morphed.as_ref().unwrap_or_else(|| self.source.mesh());
        let vertices = self
            .positions
            .iter()
            .zip(self.source.mesh().vertices())
            .map(|(position, vertex)| SceneVertex {
                position: *position,
                uv: vertex.uv,
                color,
            })
            .collect();
        SceneMesh::new(vertices, indices.to_vec())?.with_normals(
            normal_source
                .posed_normals(&self.joints, self.model)
                .map_err(|_| SceneError::InvalidGeometry)?,
        )
    }
}

/// Four-vertex, two-level skinned LOD fixture shared with downstream integration tests.
#[doc(hidden)]
#[must_use]
pub fn test_source() -> SkinnedLodMesh {
    use crate::{LOD_BARYCENTRIC_DENOMINATOR as D, LodTriangleWitness, SkinnedVertex};
    let mesh = SkinnedMesh::new(
        [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.], [0., 0., 0.]]
            .into_iter()
            .enumerate()
            .map(|(index, position)| SkinnedVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
                joints: [u16::from(index == 3), 0, 0, 0],
                weights: [u16::MAX, 0, 0, 0],
            })
            .collect(),
        vec![0, 1, 2, 0, 1, 3],
        2,
    )
    .unwrap();
    let identity = LodTriangleWitness {
        target_triangle: 0,
        weights: [[D, 0, 0], [0, D, 0], [0, 0, D]],
    };
    SkinnedLodMesh::new(
        Arc::new(mesh),
        vec![CertifiedLodVariant {
            indices: vec![0, 1, 2],
            source_to_variant: vec![
                identity,
                LodTriangleWitness {
                    target_triangle: 0,
                    weights: [[D, 0, 0], [0, D, 0], [D / 4, D / 4, D / 2]],
                },
            ],
            variant_to_source: vec![identity],
        }],
    )
    .unwrap()
}
