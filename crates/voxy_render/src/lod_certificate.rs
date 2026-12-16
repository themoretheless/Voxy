//! Geometric LOD verification independent of simplifier costs and GPU ownership.

/// Exact denominator used by the integer barycentric witness format.
pub const LOD_BARYCENTRIC_DENOMINATOR: u32 = 1 << 24;

/// Triangle surface in its own vertex domain, in common object-space units.
#[derive(Clone, Copy, Debug)]
pub struct LodSurface<'a> {
    pub positions: &'a [[f32; 3]],
    pub indices: &'a [u32],
}

/// For one source triangle, maps its three corners into one target triangle.
/// Each row is nonnegative integer barycentric weights summing to 2^24.
/// Using one target triangle makes the interpolated correspondence valid over
/// the entire source triangle, including its interior and edges.
#[derive(Clone, Copy, Debug)]
pub struct LodTriangleWitness {
    pub target_triangle: usize,
    pub weights: [[u32; 3]; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LodCertificateError {
    InvalidSurface,
    InvalidWitness,
    InvalidMorph,
}

/// One morph target transferred into a shared LOD vertex domain.
///
/// Missing position streams contribute zero displacement. `max_abs_weight` is
/// the certified weight domain: the bound holds for every finite weight vector
/// with `|weight| <= max_abs_weight` per target. Weights outside that domain are
/// rejected by callers because the envelope no longer applies. Normal deltas do
/// not participate in the geometric bound.
#[derive(Clone, Copy, Debug)]
pub struct LodMorphField<'a> {
    pub positions: Option<&'a [[f32; 3]]>,
    pub max_abs_weight: f32,
}

/// Conservative rest-geometry bounds for a morph-capable LOD level.
///
/// `static_error` is the existing static surface bound. `morph_error` additionally
/// includes the worst-case morph displacement divergence between the source
/// surface and its approximation for any weights within the declared bounds, and
/// is always at least `static_error`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodMorphBound {
    pub static_error: f64,
    pub morph_error: f64,
}

/// Verifies a symmetric surface-distance upper bound from triangle witnesses.
/// Both directions are required: one-sided coverage could miss removed islands
/// or added geometry. No closest-point claim is trusted from the producer.
/// Positions are f32; dyadic products are exact in f64 and subsequent arithmetic
/// is rounded outward. This bounds geometry only, not UVs, normals, materials,
/// topology, winding, animation or image similarity. Work is linear in witnesses.
/// # Errors
/// Rejects empty/nonfinite surfaces, invalid indices, missing triangle witnesses,
/// foreign target triangles and weights that do not sum to the denominator.
pub fn certify_lod_error(
    source: LodSurface<'_>,
    approximation: LodSurface<'_>,
    source_to_approximation: &[LodTriangleWitness],
    approximation_to_source: &[LodTriangleWitness],
) -> Result<f64, LodCertificateError> {
    validate_surface(source)?;
    validate_surface(approximation)?;
    let forward = directional_bound(source, approximation, source_to_approximation)?;
    let reverse = directional_bound(approximation, source, approximation_to_source)?;
    Ok(forward.max(reverse))
}

/// Verifies a symmetric morph-aware surface-distance envelope from triangle
/// witnesses and per-target affine displacement fields.
///
/// Morphing is linear in the source local positions and the witnesses transfer
/// each source triangle corner with the same barycentric map in both directions.
/// For a mapping corner the morphed residual is the static residual plus, per
/// target, the weight times the barycentric delta divergence. The triangle
/// inequality and outward-rounded interval arithmetic bound every weight vector
/// with `|w_j| <= max_abs_weight_j`; the maximum over all mappings bounds the
/// whole surface. This certifies rest geometry only, not normals, UVs, topology,
/// skinning or animation; skinned callers re-verify each posed, weighted surface.
/// # Errors
/// Rejects invalid surfaces, witnesses, nonfinite delta streams, mismatched
/// delta lengths, negative/nonfinite weight bounds and empty target lists.
pub fn certify_morph_lod_error(
    source: LodSurface<'_>,
    approximation: LodSurface<'_>,
    source_to_approximation: &[LodTriangleWitness],
    approximation_to_source: &[LodTriangleWitness],
    morph: &[LodMorphField<'_>],
) -> Result<LodMorphBound, LodCertificateError> {
    validate_surface(source)?;
    validate_surface(approximation)?;
    validate_morph_fields(source, approximation, morph)?;
    let static_error = certify_lod_error(
        source,
        approximation,
        source_to_approximation,
        approximation_to_source,
    )?;
    let forward = directional_morph_bound(source, approximation, source_to_approximation, morph)?;
    let reverse = directional_morph_bound(approximation, source, approximation_to_source, morph)?;
    Ok(LodMorphBound {
        static_error,
        morph_error: forward.max(reverse).max(static_error),
    })
}

pub(crate) fn validate_morph_fields(
    source: LodSurface<'_>,
    approximation: LodSurface<'_>,
    morph: &[LodMorphField<'_>],
) -> Result<(), LodCertificateError> {
    if morph.is_empty() || morph.len() > crate::MAX_MORPH_TARGETS {
        return Err(LodCertificateError::InvalidMorph);
    }
    for field in morph {
        if !field.max_abs_weight.is_finite() || field.max_abs_weight < 0.0 {
            return Err(LodCertificateError::InvalidMorph);
        }
        if let Some(positions) = field.positions
            && (positions.len() != source.positions.len()
                || positions.len() != approximation.positions.len()
                || positions.iter().flatten().any(|value| !value.is_finite()))
        {
            return Err(LodCertificateError::InvalidMorph);
        }
    }
    Ok(())
}

/// Bounds the distance between a barycentric point of `reference` and the
/// barycentric point of `target` reached through `target_weights`. All source
/// and target products are exact in f64; additions and the norm round outward.
pub(crate) fn barycentric_distance_bound(
    reference_positions: &[[f32; 3]],
    reference_triangle: [u32; 3],
    reference_weights: [u32; 3],
    target_positions: &[[f32; 3]],
    target_triangle: [u32; 3],
    target_weights: [u32; 3],
) -> Result<f64, LodCertificateError> {
    let mut squared = 0.0_f64;
    for axis in 0..3 {
        let mut reference = Interval::exact(0.0);
        for (vertex, weight) in reference_triangle.iter().zip(reference_weights) {
            let position = reference_positions
                .get(*vertex as usize)
                .ok_or(LodCertificateError::InvalidWitness)?;
            let term = f64::from(position[axis]) * f64::from(weight)
                / f64::from(LOD_BARYCENTRIC_DENOMINATOR);
            reference = reference.add(Interval::exact(term));
        }
        let mut projected = Interval::exact(0.0);
        for (vertex, weight) in target_triangle.iter().zip(target_weights) {
            let position = target_positions
                .get(*vertex as usize)
                .ok_or(LodCertificateError::InvalidWitness)?;
            let term = f64::from(position[axis]) * f64::from(weight)
                / f64::from(LOD_BARYCENTRIC_DENOMINATOR);
            projected = projected.add(Interval::exact(term));
        }
        let delta = projected.subtract(reference);
        let magnitude = delta.low.abs().max(delta.high.abs());
        let axis_squared = if magnitude == 0.0 {
            0.0
        } else {
            (magnitude * magnitude).next_up()
        };
        squared = add_up(squared, axis_squared);
    }
    Ok(if squared == 0.0 {
        0.0
    } else {
        squared.sqrt().next_up()
    })
}

fn directional_morph_bound(
    source: LodSurface<'_>,
    target: LodSurface<'_>,
    witnesses: &[LodTriangleWitness],
    morph: &[LodMorphField<'_>],
) -> Result<f64, LodCertificateError> {
    if witnesses.len() != source.indices.len() / 3 {
        return Err(LodCertificateError::InvalidWitness);
    }
    let mut bound = 0.0_f64;
    for (triangle, witness) in source.indices.chunks_exact(3).zip(witnesses) {
        let start = witness
            .target_triangle
            .checked_mul(3)
            .ok_or(LodCertificateError::InvalidWitness)?;
        let end = start
            .checked_add(3)
            .ok_or(LodCertificateError::InvalidWitness)?;
        let mapped = target
            .indices
            .get(start..end)
            .ok_or(LodCertificateError::InvalidWitness)?;
        let reference_triangle = [triangle[0], triangle[1], triangle[2]];
        let target_triangle = [mapped[0], mapped[1], mapped[2]];
        for (corner, target_weights) in witness.weights.into_iter().enumerate() {
            let mut reference_weights = [0_u32; 3];
            reference_weights[corner] = LOD_BARYCENTRIC_DENOMINATOR;
            let static_distance = barycentric_distance_bound(
                source.positions,
                reference_triangle,
                reference_weights,
                target.positions,
                target_triangle,
                target_weights,
            )?;
            let mut total = static_distance;
            for field in morph {
                let Some(positions) = field.positions else {
                    continue;
                };
                let divergence = barycentric_distance_bound(
                    positions,
                    reference_triangle,
                    reference_weights,
                    positions,
                    target_triangle,
                    target_weights,
                )?;
                if divergence != 0.0 && field.max_abs_weight != 0.0 {
                    total = add_up(total, mul_up(divergence, f64::from(field.max_abs_weight)));
                }
            }
            bound = bound.max(total);
        }
    }
    Ok(bound)
}

pub(crate) fn validate_surface(surface: LodSurface<'_>) -> Result<(), LodCertificateError> {
    if surface.positions.is_empty()
        || surface.indices.is_empty()
        || !surface.indices.len().is_multiple_of(3)
        || surface.positions.iter().flatten().any(|p| !p.is_finite())
        || surface
            .indices
            .iter()
            .any(|i| *i as usize >= surface.positions.len())
    {
        return Err(LodCertificateError::InvalidSurface);
    }
    Ok(())
}

pub(crate) fn directional_bound(
    source: LodSurface<'_>,
    target: LodSurface<'_>,
    witnesses: &[LodTriangleWitness],
) -> Result<f64, LodCertificateError> {
    if witnesses.len() != source.indices.len() / 3 {
        return Err(LodCertificateError::InvalidWitness);
    }
    let mut bound = 0.0_f64;
    for (triangle, witness) in source.indices.chunks_exact(3).zip(witnesses) {
        let start = witness
            .target_triangle
            .checked_mul(3)
            .ok_or(LodCertificateError::InvalidWitness)?;
        let end = start
            .checked_add(3)
            .ok_or(LodCertificateError::InvalidWitness)?;
        let mapped = target
            .indices
            .get(start..end)
            .ok_or(LodCertificateError::InvalidWitness)?;
        for (corner, weights) in triangle.iter().zip(witness.weights) {
            if weights.iter().map(|w| u64::from(*w)).sum::<u64>()
                != u64::from(LOD_BARYCENTRIC_DENOMINATOR)
            {
                return Err(LodCertificateError::InvalidWitness);
            }
            let point = source.positions[*corner as usize];
            let mut squared = 0.0_f64;
            for (axis, coordinate) in point.into_iter().enumerate() {
                let mut projected = Interval::exact(0.0);
                for (index, weight) in mapped.iter().zip(weights) {
                    // f32 significand <=24 bits, integer <=25 bits; product fits
                    // in f64. Division by a power of two is also exact here.
                    let term = f64::from(target.positions[*index as usize][axis])
                        * f64::from(weight)
                        / f64::from(LOD_BARYCENTRIC_DENOMINATOR);
                    projected = projected.add(Interval::exact(term));
                }
                let delta = projected.subtract_exact(f64::from(coordinate));
                let magnitude = delta.low.abs().max(delta.high.abs());
                let axis_squared = if magnitude == 0.0 {
                    0.0
                } else {
                    (magnitude * magnitude).next_up()
                };
                squared = add_up(squared, axis_squared);
            }
            let distance = if squared == 0.0 {
                0.0
            } else {
                squared.sqrt().next_up()
            };
            bound = bound.max(distance);
        }
    }
    Ok(bound)
}

/// Proxy points are only used for distance evaluation; coverage uses exact
/// dyadic coordinates. The returned radius bounds f32 proxy quantization.
// Quantization is explicitly bounded below.
pub(crate) fn barycentric_proxy(triangle: [[f32; 3]; 3], weights: [u32; 3]) -> ([f32; 3], f64) {
    let mut point = [0.0_f32; 3];
    let mut squared = 0.0;
    for (axis, coordinate) in point.iter_mut().enumerate() {
        let mut interval = Interval::exact(0.0);
        let mut approximate = 0.0;
        for (vertex, weight) in triangle.into_iter().zip(weights) {
            let term = f64::from(vertex[axis]) * f64::from(weight)
                / f64::from(LOD_BARYCENTRIC_DENOMINATOR);
            interval = interval.add(Interval::exact(term));
            approximate += term;
        }
        *coordinate = approximate as f32;
        let delta = interval.subtract_exact(f64::from(*coordinate));
        let magnitude = delta.low.abs().max(delta.high.abs());
        let axis_squared = if magnitude == 0.0 {
            0.0
        } else {
            (magnitude * magnitude).next_up()
        };
        squared = add_up(squared, axis_squared);
    }
    let radius = if squared == 0.0 {
        0.0
    } else {
        squared.sqrt().next_up()
    };
    (point, radius)
}

#[derive(Clone, Copy)]
struct Interval {
    low: f64,
    high: f64,
}
impl Interval {
    fn exact(value: f64) -> Self {
        Self {
            low: value,
            high: value,
        }
    }
    fn add(self, other: Self) -> Self {
        if other.low == 0.0 && other.high == 0.0 {
            return self;
        }
        if self.low == 0.0 && self.high == 0.0 {
            return other;
        }
        Self {
            low: (self.low + other.low).next_down(),
            high: (self.high + other.high).next_up(),
        }
    }
    // Singleton interval identity; tolerance would underbound.
    fn subtract_exact(self, value: f64) -> Self {
        if self.low == value && self.high == value {
            return Self::exact(0.0);
        }
        Self {
            low: (self.low - value).next_down(),
            high: (self.high - value).next_up(),
        }
    }
    fn subtract(self, other: Self) -> Self {
        if self.low == other.low && self.high == other.high {
            return Self::exact(0.0);
        }
        Self {
            low: (self.low - other.high).next_down(),
            high: (self.high - other.low).next_up(),
        }
    }
}
fn mul_up(a: f64, b: f64) -> f64 {
    if a == 0.0 || b == 0.0 {
        0.0
    } else {
        (a * b).next_up()
    }
}
fn add_up(a: f64, b: f64) -> f64 {
    if a == 0.0 {
        b
    } else if b == 0.0 {
        a
    } else {
        (a + b).next_up()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: u32 = LOD_BARYCENTRIC_DENOMINATOR;
    const IDENTITY: LodTriangleWitness = LodTriangleWitness {
        target_triangle: 0,
        weights: [[D, 0, 0], [0, D, 0], [0, 0, D]],
    };
    const TRIANGLE: [[f32; 3]; 3] = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
    const INDICES: [u32; 3] = [0, 1, 2];
    fn surface(positions: &[[f32; 3]]) -> LodSurface<'_> {
        LodSurface {
            positions,
            indices: &INDICES,
        }
    }
    #[test]
    fn identical_and_translated_surfaces() {
        let base = surface(&TRIANGLE);
        assert_eq!(
            certify_lod_error(base, base, &[IDENTITY], &[IDENTITY]),
            Ok(0.0)
        );
        let shifted = TRIANGLE.map(|[x, y, z]| [x, y, z + 2.]);
        let bound = certify_lod_error(base, surface(&shifted), &[IDENTITY], &[IDENTITY]).unwrap();
        assert!((2.0..2.000_000_000_001).contains(&bound));
    }
    #[test]
    fn square_to_triangle_bounds_removed_interior() {
        let positions = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [1., 1., 0.]];
        let square = LodSurface {
            positions: &positions,
            indices: &[0, 1, 3, 0, 3, 2],
        };
        let triangle = LodSurface {
            positions: &positions,
            indices: &[0, 1, 2],
        };
        let midpoint = [0, D / 2, D / 2];
        let forward = [
            LodTriangleWitness {
                target_triangle: 0,
                weights: [[D, 0, 0], [0, D, 0], midpoint],
            },
            LodTriangleWitness {
                target_triangle: 0,
                weights: [[D, 0, 0], midpoint, [0, 0, D]],
            },
        ];
        let reverse = [LodTriangleWitness {
            target_triangle: 0,
            weights: [[D, 0, 0], [0, D, 0], [D / 2, 0, D / 2]],
        }];
        let bound = certify_lod_error(square, triangle, &forward, &reverse).unwrap();
        assert!(bound >= 0.5_f64.sqrt());
        assert!(bound < 0.708);
    }
    #[test]
    fn rejects_untrusted_or_incomplete_witnesses() {
        let base = surface(&TRIANGLE);
        assert_eq!(
            certify_lod_error(base, base, &[], &[IDENTITY]),
            Err(LodCertificateError::InvalidWitness)
        );
        let mut witness = IDENTITY;
        witness.weights[0][0] = u32::MAX;
        assert_eq!(
            certify_lod_error(base, base, &[witness], &[IDENTITY]),
            Err(LodCertificateError::InvalidWitness)
        );
        witness = IDENTITY;
        witness.target_triangle = usize::MAX;
        assert_eq!(
            certify_lod_error(base, base, &[witness], &[IDENTITY]),
            Err(LodCertificateError::InvalidWitness)
        );
        let bad = LodSurface {
            positions: &TRIANGLE,
            indices: &[0, 1, 3],
        };
        assert_eq!(
            certify_lod_error(base, bad, &[IDENTITY], &[IDENTITY]),
            Err(LodCertificateError::InvalidSurface)
        );
    }
    #[test]
    fn reverse_direction_detects_removed_island() {
        let positions = [
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 1., 0.],
            [0., 0., 10.],
            [1., 0., 10.],
            [0., 1., 10.],
        ];
        let islands = LodSurface {
            positions: &positions,
            indices: &[0, 1, 2, 3, 4, 5],
        };
        let retained = surface(&TRIANGLE);
        assert_eq!(
            certify_lod_error(retained, islands, &[IDENTITY], &[IDENTITY]),
            Err(LodCertificateError::InvalidWitness)
        );
        let bound =
            certify_lod_error(retained, islands, &[IDENTITY], &[IDENTITY, IDENTITY]).unwrap();
        assert!((10.0..10.000_000_000_001).contains(&bound));
    }
    #[test]
    fn fractional_witness_and_extreme_finite_coordinates() {
        let base = surface(&TRIANGLE);
        let witness = LodTriangleWitness {
            target_triangle: 0,
            weights: [[D / 2, D / 2, 0]; 3],
        };
        let bound = certify_lod_error(base, base, &[witness], &[witness]).unwrap();
        assert!(bound >= 1.25_f64.sqrt());
        let large = TRIANGLE.map(|_| [f32::MAX; 3]);
        let small = TRIANGLE.map(|_| [-f32::MAX; 3]);
        let bound =
            certify_lod_error(surface(&large), surface(&small), &[IDENTITY], &[IDENTITY]).unwrap();
        assert!(bound.is_finite() && bound >= 2.0 * f64::from(f32::MAX) * 3.0_f64.sqrt());
    }

    fn morph_surfaces() -> ([[f32; 3]; 4], [u32; 6], [u32; 3]) {
        (
            [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.], [0., 0., 0.5]],
            [0, 1, 2, 0, 1, 3],
            [0, 1, 2],
        )
    }
    fn morph_witnesses() -> (LodTriangleWitness, LodTriangleWitness) {
        let identity = LodTriangleWitness {
            target_triangle: 0,
            weights: [[D, 0, 0], [0, D, 0], [0, 0, D]],
        };
        let mapped = LodTriangleWitness {
            target_triangle: 0,
            weights: [[D, 0, 0], [0, D, 0], [D / 4, D / 4, D / 2]],
        };
        (identity, mapped)
    }
    #[test]
    fn morph_envelope_adds_bounded_delta_divergence_to_static_error() {
        let (positions, base, coarse) = morph_surfaces();
        let source = LodSurface {
            positions: &positions,
            indices: &base,
        };
        let approximation = LodSurface {
            positions: &positions,
            indices: &coarse,
        };
        let (identity, mapped) = morph_witnesses();
        let forward = [identity, mapped];
        let reverse = [identity];
        // A lifted vertex is flattened by the coarse triangle: static error 0.5.
        let static_only = certify_morph_lod_error(
            source,
            approximation,
            &forward,
            &reverse,
            &[LodMorphField {
                positions: None,
                max_abs_weight: 3.0,
            }],
        )
        .unwrap();
        assert!((static_only.static_error - 0.5).abs() < 1e-12);
        assert_eq!(static_only.morph_error, static_only.static_error);

        // Target 1 moves only the lifted vertex by +4 on Z; the coarse triangle
        // has no such delta at its barycentric image, so divergence is 4.
        let delta = [[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [0., 0., 4.]];
        let target = [LodMorphField {
            positions: Some(&delta),
            max_abs_weight: 0.5,
        }];
        let bound =
            certify_morph_lod_error(source, approximation, &forward, &reverse, &target).unwrap();
        assert!((bound.static_error - 0.5).abs() < 1e-12);
        assert!(bound.morph_error >= 2.5 && bound.morph_error < 2.500_000_1);
        let target = [LodMorphField {
            positions: Some(&delta),
            max_abs_weight: 2.0,
        }];
        let bound =
            certify_morph_lod_error(source, approximation, &forward, &reverse, &target).unwrap();
        assert!(bound.morph_error >= 8.5 && bound.morph_error < 8.500_000_1);
        // A uniform translation is exactly represented on both surfaces.
        let shift = [[2., 0., 0.]; 4];
        let translated = [LodMorphField {
            positions: Some(&shift),
            max_abs_weight: 10.0,
        }];
        let bound = certify_morph_lod_error(source, approximation, &forward, &reverse, &translated)
            .unwrap();
        assert!((bound.morph_error - bound.static_error).abs() < 1e-12);
    }
    #[test]
    fn morph_rejects_invalid_bounds_streams_and_empty_targets() {
        let (positions, base, coarse) = morph_surfaces();
        let source = LodSurface {
            positions: &positions,
            indices: &base,
        };
        let approximation = LodSurface {
            positions: &positions,
            indices: &coarse,
        };
        let (identity, mapped) = morph_witnesses();
        let forward = [identity, mapped];
        let reverse = [identity];
        let delta = [[0., 0., 0.]; 4];
        for field in [
            LodMorphField {
                positions: Some(&delta),
                max_abs_weight: -0.1,
            },
            LodMorphField {
                positions: Some(&delta),
                max_abs_weight: f32::NAN,
            },
            LodMorphField {
                positions: Some(&delta[..3]),
                max_abs_weight: 1.0,
            },
        ] {
            assert_eq!(
                certify_morph_lod_error(source, approximation, &forward, &reverse, &[field]),
                Err(LodCertificateError::InvalidMorph)
            );
        }
        assert_eq!(
            certify_morph_lod_error(source, approximation, &forward, &reverse, &[]),
            Err(LodCertificateError::InvalidMorph)
        );
        let mut nonfinite = delta;
        nonfinite[0][1] = f32::INFINITY;
        assert_eq!(
            certify_morph_lod_error(
                source,
                approximation,
                &forward,
                &reverse,
                &[LodMorphField {
                    positions: Some(&nonfinite),
                    max_abs_weight: 1.0,
                }]
            ),
            Err(LodCertificateError::InvalidMorph)
        );
    }
}
