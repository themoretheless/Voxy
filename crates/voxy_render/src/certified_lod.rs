use crate::{
    LodCertificateError, LodError, LodIndexSet, LodMorphField, LodSurface, LodTriangleWitness,
    certify_lod_error, certify_morph_lod_error,
};
use std::sync::Arc;

/// Importer input; the constructor verifies witnesses and derives errors itself.
#[derive(Debug)]
pub struct CertifiedLodVariant {
    pub indices: Vec<u32>,
    pub source_to_variant: Vec<LodTriangleWitness>,
    pub variant_to_source: Vec<LodTriangleWitness>,
}

/// Complete subdivision witnesses for an immutable shared-vertex variant.
#[derive(Debug)]
pub struct CertifiedLodSubdivisionVariant {
    pub indices: Vec<u32>,
    pub source_to_variant: Vec<crate::LodSubdivisionWitness>,
    pub variant_to_source: Vec<crate::LodSubdivisionWitness>,
}

/// Longest accepted morph target schema name in an archive or in-memory proof.
pub const MAX_MORPH_TARGET_NAME_BYTES: usize = 256;

/// One morph target certified in the shared LOD vertex domain.
///
/// `positions` and `normals` are additive deltas indexed by the same source
/// vertex order as the certified LOD positions. At least one stream is present.
/// `max_abs_weight` is the certified weight domain; runtime consumers must not
/// select a proven level for weights outside `|w_j| <= max_abs_weight`. `name`
/// is the immutable morph property name used to reject schema-mismatched
/// archives (for example `node1.weight0`).
#[derive(Clone, Debug, PartialEq)]
pub struct CertifiedMorphTarget {
    pub name: Arc<str>,
    pub positions: Option<Vec<[f32; 3]>>,
    pub normals: Option<Vec<[f32; 3]>>,
    pub max_abs_weight: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CertifiedLodError {
    Certificate(LodCertificateError),
    Levels(LodError),
}

/// Verified immutable geometry errors bound to exact position bits and indices.
/// Verification witnesses remain owned so restoration can repeat the proof.
#[derive(Debug)]
pub struct CertifiedLodIndexSet {
    positions: Box<[[f32; 3]]>,
    indices: LodIndexSet,
    verification: Verification,
    morph: Option<Box<[CertifiedMorphTarget]>>,
}
#[derive(Debug)]
struct WholeWitnesses {
    forward: Vec<LodTriangleWitness>,
    reverse: Vec<LodTriangleWitness>,
}
#[derive(Debug)]
struct SubdivisionWitnesses {
    forward: Vec<crate::LodSubdivisionWitness>,
    reverse: Vec<crate::LodSubdivisionWitness>,
}
#[derive(Debug)]
enum Verification {
    Whole(Box<[WholeWitnesses]>),
    Subdivided(Box<[SubdivisionWitnesses]>),
}
mod checkpoint;
pub use checkpoint::{CertifiedLodCheckpoint, CertifiedLodCheckpointError};
impl CertifiedLodIndexSet {
    /// Verifies complete subdivided coverage directly against the original mesh.
    /// Each published error is a conservative monotonic envelope of verified bounds.
    /// # Errors
    /// Rejects invalid surfaces, incomplete cells, excessive depth and increasing counts.
    pub fn new_subdivided(
        positions: Vec<[f32; 3]>,
        base: Vec<u32>,
        variants: Vec<CertifiedLodSubdivisionVariant>,
    ) -> Result<Self, CertifiedLodError> {
        validate_base(&positions, &base)?;
        let mut levels = vec![(0.0, base)];
        let mut error = 0.0_f64;
        let mut proofs = Vec::new();
        for variant in variants {
            let measured = crate::certify_subdivided_lod_error(
                LodSurface {
                    positions: &positions,
                    indices: &levels[0].1,
                },
                LodSurface {
                    positions: &positions,
                    indices: &variant.indices,
                },
                &variant.source_to_variant,
                &variant.variant_to_source,
            )
            .map_err(CertifiedLodError::Certificate)?;
            error = error.max(measured);
            levels.push((error, variant.indices));
            proofs.push(SubdivisionWitnesses {
                forward: variant.source_to_variant,
                reverse: variant.variant_to_source,
            });
        }
        finish(
            positions,
            levels,
            Verification::Subdivided(proofs.into_boxed_slice()),
            None,
        )
    }
    /// Verifies complete subdivided morph-aware coverage directly against the
    /// original mesh. Each published error is a monotonic envelope of the
    /// static bound plus the worst-case morph divergence for weights within the
    /// per-target bounds. Skinning, poses, normals and other attributes remain
    /// uncertified here and must be re-verified by skinned consumers.
    /// # Errors
    /// Rejects invalid surfaces, morph streams/names/bounds, incomplete cells,
    /// excessive depth and increasing counts.
    pub fn new_subdivided_morph(
        positions: Vec<[f32; 3]>,
        base: Vec<u32>,
        variants: Vec<CertifiedLodSubdivisionVariant>,
        morph: Vec<CertifiedMorphTarget>,
    ) -> Result<Self, CertifiedLodError> {
        let errors = morph_subdivided_levels(&positions, &base, &variants, &morph)?;
        let mut levels = vec![(0.0, base)];
        let mut proofs = Vec::new();
        for (variant, error) in variants.into_iter().zip(errors.into_iter().skip(1)) {
            levels.push((error, variant.indices));
            proofs.push(SubdivisionWitnesses {
                forward: variant.source_to_variant,
                reverse: variant.variant_to_source,
            });
        }
        finish(
            positions,
            levels,
            Verification::Subdivided(proofs.into_boxed_slice()),
            Some(morph.into_boxed_slice()),
        )
    }
    /// Verifies every variant against the original surface, never a preceding
    /// approximation. Errors form a conservative monotonic envelope of verified
    /// bounds. This does not certify UVs, normals, colors, materials or animation.
    /// # Errors
    /// Rejects invalid surfaces/witnesses or increasing triangle counts.
    pub fn new(
        positions: Vec<[f32; 3]>,
        base: Vec<u32>,
        variants: Vec<CertifiedLodVariant>,
    ) -> Result<Self, CertifiedLodError> {
        validate_base(&positions, &base)?;
        let mut levels = vec![(0.0, base)];
        let mut error = 0.0_f64;
        let mut proofs = Vec::new();
        for variant in variants {
            let measured = certify_lod_error(
                LodSurface {
                    positions: &positions,
                    indices: &levels[0].1,
                },
                LodSurface {
                    positions: &positions,
                    indices: &variant.indices,
                },
                &variant.source_to_variant,
                &variant.variant_to_source,
            )
            .map_err(CertifiedLodError::Certificate)?;
            error = error.max(measured);
            levels.push((error, variant.indices));
            proofs.push(WholeWitnesses {
                forward: variant.source_to_variant,
                reverse: variant.variant_to_source,
            });
        }
        finish(
            positions,
            levels,
            Verification::Whole(proofs.into_boxed_slice()),
            None,
        )
    }
    /// Verifies whole-triangle morph-aware coverage directly against the original
    /// mesh. Errors form a conservative monotonic envelope under the declared
    /// weight bounds; see [`Self::new_subdivided_morph`] for scope limits.
    /// # Errors
    /// Rejects invalid surfaces, morph streams/names/bounds, invalid witnesses or
    /// increasing triangle counts.
    pub fn new_morph(
        positions: Vec<[f32; 3]>,
        base: Vec<u32>,
        variants: Vec<CertifiedLodVariant>,
        morph: Vec<CertifiedMorphTarget>,
    ) -> Result<Self, CertifiedLodError> {
        let errors = morph_whole_levels(&positions, &base, &variants, &morph)?;
        let mut levels = vec![(0.0, base)];
        let mut proofs = Vec::new();
        for (variant, error) in variants.into_iter().zip(errors.into_iter().skip(1)) {
            levels.push((error, variant.indices));
            proofs.push(WholeWitnesses {
                forward: variant.source_to_variant,
                reverse: variant.variant_to_source,
            });
        }
        finish(
            positions,
            levels,
            Verification::Whole(proofs.into_boxed_slice()),
            Some(morph.into_boxed_slice()),
        )
    }
    #[must_use]
    pub fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    #[must_use]
    pub fn indices(&self) -> &LodIndexSet {
        &self.indices
    }
    /// Certified morph targets, or None for an ordinary static LOD archive.
    #[must_use]
    pub fn morph_targets(&self) -> Option<&[CertifiedMorphTarget]> {
        self.morph.as_deref()
    }
    pub(crate) fn matches_positions(&self, positions: impl Iterator<Item = [f32; 3]>) -> bool {
        let mut positions = positions;
        self.positions.iter().all(|expected| {
            positions
                .next()
                .is_some_and(|actual| actual.map(f32::to_bits) == expected.map(f32::to_bits))
        }) && positions.next().is_none()
    }
}

fn validate_base(positions: &[[f32; 3]], base: &[u32]) -> Result<(), CertifiedLodError> {
    if positions.iter().flatten().any(|p| !p.is_finite()) {
        return Err(CertifiedLodError::Certificate(
            LodCertificateError::InvalidSurface,
        ));
    }
    LodIndexSet::new(positions.len(), vec![(0.0, base.to_vec())])
        .map_err(CertifiedLodError::Levels)?;
    Ok(())
}

pub(crate) fn validate_morph_targets(
    positions: &[[f32; 3]],
    targets: &[CertifiedMorphTarget],
) -> Result<(), CertifiedLodError> {
    let invalid = || CertifiedLodError::Certificate(LodCertificateError::InvalidMorph);
    if targets.is_empty() || targets.len() > crate::MAX_MORPH_TARGETS {
        return Err(invalid());
    }
    let mut names: Vec<&str> = Vec::with_capacity(targets.len());
    for target in targets {
        if target.name.is_empty()
            || target.name.len() > MAX_MORPH_TARGET_NAME_BYTES
            || names.contains(&target.name.as_ref())
            || !target.max_abs_weight.is_finite()
            || target.max_abs_weight < 0.0
            || (target.positions.is_none() && target.normals.is_none())
        {
            return Err(invalid());
        }
        names.push(&target.name);
        for stream in [target.positions.as_ref(), target.normals.as_ref()]
            .into_iter()
            .flatten()
        {
            if stream.len() != positions.len()
                || stream.iter().flatten().any(|value| !value.is_finite())
            {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

pub(crate) fn morph_fields(targets: &[CertifiedMorphTarget]) -> Vec<LodMorphField<'_>> {
    targets
        .iter()
        .map(|target| LodMorphField {
            positions: target.positions.as_deref(),
            max_abs_weight: target.max_abs_weight,
        })
        .collect()
}

/// Cumulative morph-aware error per level, including the exact base at index 0.
pub(crate) fn morph_whole_levels(
    positions: &[[f32; 3]],
    base: &[u32],
    variants: &[CertifiedLodVariant],
    targets: &[CertifiedMorphTarget],
) -> Result<Vec<f64>, CertifiedLodError> {
    validate_base(positions, base)?;
    validate_morph_targets(positions, targets)?;
    let fields = morph_fields(targets);
    let mut errors = vec![0.0_f64];
    let mut error = 0.0_f64;
    for variant in variants {
        let measured = certify_morph_lod_error(
            LodSurface {
                positions,
                indices: base,
            },
            LodSurface {
                positions,
                indices: &variant.indices,
            },
            &variant.source_to_variant,
            &variant.variant_to_source,
            &fields,
        )
        .map_err(CertifiedLodError::Certificate)?;
        error = error.max(measured.morph_error);
        errors.push(error);
    }
    Ok(errors)
}

/// Cumulative subdivided morph-aware error per level, including base at index 0.
pub(crate) fn morph_subdivided_levels(
    positions: &[[f32; 3]],
    base: &[u32],
    variants: &[CertifiedLodSubdivisionVariant],
    targets: &[CertifiedMorphTarget],
) -> Result<Vec<f64>, CertifiedLodError> {
    validate_base(positions, base)?;
    validate_morph_targets(positions, targets)?;
    let fields = morph_fields(targets);
    let mut errors = vec![0.0_f64];
    let mut error = 0.0_f64;
    for variant in variants {
        let measured = crate::certify_subdivided_morph_lod_error(
            LodSurface {
                positions,
                indices: base,
            },
            LodSurface {
                positions,
                indices: &variant.indices,
            },
            &variant.source_to_variant,
            &variant.variant_to_source,
            &fields,
        )
        .map_err(CertifiedLodError::Certificate)?;
        error = error.max(measured.morph_error);
        errors.push(error);
    }
    Ok(errors)
}

fn finish(
    positions: Vec<[f32; 3]>,
    levels: Vec<(f64, Vec<u32>)>,
    verification: Verification,
    morph: Option<Box<[CertifiedMorphTarget]>>,
) -> Result<CertifiedLodIndexSet, CertifiedLodError> {
    let indices = LodIndexSet::new(positions.len(), levels).map_err(CertifiedLodError::Levels)?;
    Ok(CertifiedLodIndexSet {
        positions: positions.into_boxed_slice(),
        indices,
        verification,
        morph,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LOD_BARYCENTRIC_DENOMINATOR as D;
    pub(super) const POSITIONS: [[f32; 3]; 4] =
        [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [1., 1., 0.]];
    pub(super) fn variant() -> CertifiedLodVariant {
        CertifiedLodVariant {
            indices: vec![0, 1, 2],
            source_to_variant: vec![
                LodTriangleWitness {
                    target_triangle: 0,
                    weights: [[D, 0, 0], [0, D, 0], [0, D / 2, D / 2]],
                },
                LodTriangleWitness {
                    target_triangle: 0,
                    weights: [[D, 0, 0], [0, D / 2, D / 2], [0, 0, D]],
                },
            ],
            variant_to_source: vec![LodTriangleWitness {
                target_triangle: 0,
                weights: [[D, 0, 0], [0, D, 0], [D / 2, 0, D / 2]],
            }],
        }
    }
    pub(super) fn subdivided_variant() -> CertifiedLodSubdivisionVariant {
        let source = LodSurface {
            positions: &POSITIONS,
            indices: &[0, 1, 3, 0, 3, 2],
        };
        let approximation = LodSurface {
            positions: &POSITIONS,
            indices: &[0, 1, 2],
        };
        let generated =
            crate::generate_subdivided_lod_witnesses(source, approximation, 0, 100).unwrap();
        CertifiedLodSubdivisionVariant {
            indices: vec![0, 1, 2],
            source_to_variant: generated.source_to_approximation,
            variant_to_source: generated.approximation_to_source,
        }
    }
    #[test]
    fn derives_bound_and_binds_exact_source_bits() {
        let artifact =
            CertifiedLodIndexSet::new(POSITIONS.to_vec(), vec![0, 1, 3, 0, 3, 2], vec![variant()])
                .unwrap();
        let levels = artifact.indices().levels();
        assert_eq!(levels[0].index_count, 6);
        assert_eq!(levels[1].index_count, 3);
        assert!(levels[1].object_error >= 0.5_f64.sqrt());
        assert!(levels[1].object_error < 0.708);
        assert!(artifact.matches_positions(POSITIONS.into_iter()));
        let mut changed = POSITIONS;
        changed[3][2] = 1.0;
        assert!(!artifact.matches_positions(changed.into_iter()));
        changed = POSITIONS;
        changed[0][0] = -0.0;
        assert!(!artifact.matches_positions(changed.into_iter()));
        assert!(!artifact.matches_positions(POSITIONS[..3].iter().copied()));
    }
    #[test]
    fn rejects_unverified_artifacts_and_invalid_base() {
        let mut broken = variant();
        broken.variant_to_source.clear();
        assert!(matches!(
            CertifiedLodIndexSet::new(POSITIONS.to_vec(), vec![0, 1, 3, 0, 3, 2], vec![broken]),
            Err(CertifiedLodError::Certificate(
                LodCertificateError::InvalidWitness
            ))
        ));
        assert!(CertifiedLodIndexSet::new(POSITIONS.to_vec(), vec![], vec![]).is_err());
        let mut nonfinite = POSITIONS;
        nonfinite[0][0] = f32::NAN;
        assert!(CertifiedLodIndexSet::new(nonfinite.to_vec(), vec![0, 1, 2], vec![]).is_err());
    }

    fn morph_targets() -> Vec<CertifiedMorphTarget> {
        vec![CertifiedMorphTarget {
            name: Arc::from("node1.weight0"),
            positions: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [0., 0., 4.]]),
            normals: None,
            max_abs_weight: 2.0,
        }]
    }
    #[test]
    fn morph_constructors_publish_weight_bounded_envelopes() {
        let artifact = CertifiedLodIndexSet::new_subdivided_morph(
            POSITIONS.to_vec(),
            vec![0, 1, 3, 0, 3, 2],
            vec![subdivided_variant()],
            morph_targets(),
        )
        .unwrap();
        let levels = artifact.indices().levels();
        assert!(levels[1].object_error >= 8.0);
        assert_eq!(
            artifact.morph_targets().unwrap()[0].name.as_ref(),
            "node1.weight0"
        );
        assert_eq!(artifact.indices().indices(1), Some([0, 1, 2].as_slice()));
        let whole = CertifiedLodIndexSet::new_morph(
            POSITIONS.to_vec(),
            vec![0, 1, 3, 0, 3, 2],
            vec![variant()],
            vec![CertifiedMorphTarget {
                name: Arc::from("node1.weight0"),
                positions: None,
                normals: Some(vec![[0., 0., 0.]; 4]),
                max_abs_weight: 1.0,
            }],
        )
        .unwrap();
        // Normal-only targets do not affect the geometric envelope.
        let whole_error = whole.indices().levels()[1].object_error;
        assert!(whole_error >= 0.5_f64.sqrt() && whole_error < 0.708);
        assert!(artifact.indices().levels()[1].object_error >= 8.0);
    }
    #[test]
    fn morph_constructors_reject_bad_schema_and_checkpoint_morph_proofs() {
        let variant = variant();
        let build = |targets: Vec<CertifiedMorphTarget>| {
            CertifiedLodIndexSet::new_morph(
                POSITIONS.to_vec(),
                vec![0, 1, 3, 0, 3, 2],
                vec![CertifiedLodVariant {
                    indices: variant.indices.clone(),
                    source_to_variant: variant.source_to_variant.clone(),
                    variant_to_source: variant.variant_to_source.clone(),
                }],
                targets,
            )
        };
        let mut duplicate = morph_targets();
        duplicate.push(morph_targets().remove(0));
        assert!(build(duplicate).is_err());
        let mut empty_name = morph_targets();
        empty_name[0].name = Arc::from("");
        assert!(build(empty_name).is_err());
        let mut empty_streams = morph_targets();
        empty_streams[0].positions = None;
        assert!(build(empty_streams).is_err());
        let mut long_name = morph_targets();
        long_name[0].name = "x".repeat(MAX_MORPH_TARGET_NAME_BYTES + 1).into();
        assert!(build(long_name).is_err());
        let artifact = CertifiedLodIndexSet::new_subdivided_morph(
            POSITIONS.to_vec(),
            vec![0, 1, 3, 0, 3, 2],
            vec![subdivided_variant()],
            morph_targets(),
        )
        .unwrap();
        let limits = crate::LodArchiveLimits {
            bytes: 4096,
            positions: 4,
            levels: 2,
            indices: 9,
            cells: 3,
        };
        let checkpoint = artifact.checkpoint(limits).unwrap();
        let json = checkpoint.to_json(limits.bytes).unwrap();
        let restored = crate::CertifiedLodCheckpoint::from_json(&json, limits.bytes)
            .unwrap()
            .prepare(limits)
            .unwrap();
        assert_eq!(
            restored.morph_targets().unwrap(),
            artifact.morph_targets().unwrap()
        );
        assert_eq!(
            restored.indices().levels()[1].object_error.to_bits(),
            artifact.indices().levels()[1].object_error.to_bits()
        );
        assert_eq!(restored.checkpoint(limits).unwrap(), checkpoint);
        // Tampered proof data rejects or changes derived geometry; a forged
        // non-finite delta cannot restore.
        let tampered = json.replace("1082130432", "4290772992");
        assert_ne!(tampered, json);
        assert!(
            crate::CertifiedLodCheckpoint::from_json(&tampered, limits.bytes)
                .and_then(|checkpoint| checkpoint.prepare(limits))
                .is_err()
        );
    }
}
