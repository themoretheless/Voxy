//! Bounded little-endian certified LOD archives.
//!
//! Legacy static/skinned archives use magic `VOXYLCD1`:
//! `[magic:8][u32 positions][f32x3 positions][u32 base_count][u32 base...]`
//! `[u32 variant_count]{[u32 index_count][u32 indices...][witnesses...]}*`.
//! Witnesses are complete subdivision cells (`u8 depth`, `u32 cell_count`,
//! cells of `u32 target_triangle` and `3x3 u32` barycentric weights) in both
//! directions. Legacy bytes are unchanged by morph support.
//!
//! Morph archives use `VOXYMCD1` with the identical geometry/witness prefix,
//! followed by `[u32 target_count]` and, per target,
//! `[u32 name_len][utf8 name][u32 max_abs_weight_bits][u8 flags]` and for each
//! set flag bit (`1` positions, `2` normals) a delta stream
//! `[u32 count][f32x3 count]`. Counts equal the base vertex count and deltas are
//! indexed in the shared source vertex order. Deltas are glTF-style additive
//! local-space offsets applied before skinning; weights are neither normalized
//! nor clamped. The morph-aware envelope applies only to
//! `|weight_j| <= max_abs_weight_j`, is derived by the decoder from geometry,
//! witnesses and delta streams, and no serialized error scalar is trusted.
//! All integers/floats are little-endian; `f32` values are stored as raw bits.
use crate::{
    CertifiedLodError, CertifiedLodIndexSet, CertifiedLodSubdivisionVariant, CertifiedMorphTarget,
    LodSubdivisionWitness, LodTriangleWitness, MAX_MORPH_TARGET_NAME_BYTES, SkinnedLodMesh,
    SkinnedMesh, SkinnedMorphMesh,
};
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"VOXYLCD1";
/// Morph-aware archive magic. Legacy `VOXYLCD1` bytes remain unchanged.
const MORPH_MAGIC: &[u8; 8] = b"VOXYMCD1";
/// Cumulative limits, including both witness directions and all index variants.
#[derive(Clone, Copy, Debug)]
pub struct LodArchiveLimits {
    pub bytes: usize,
    pub positions: usize,
    pub levels: usize,
    pub indices: usize,
    pub cells: usize,
}
/// Cumulative limits for a morph-aware archive, including morph targets and
/// their position/normal delta vectors. `bytes` bounds the complete payload.
#[derive(Clone, Copy, Debug)]
pub struct MorphLodArchiveLimits {
    pub bytes: usize,
    pub positions: usize,
    pub levels: usize,
    pub indices: usize,
    pub cells: usize,
    pub morphs: usize,
    pub morph_vectors: usize,
}
impl MorphLodArchiveLimits {
    fn core(self) -> LodArchiveLimits {
        LodArchiveLimits {
            bytes: self.bytes,
            positions: self.positions,
            levels: self.levels,
            indices: self.indices,
            cells: self.cells,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LodArchiveError {
    InvalidFormat,
    BudgetExceeded,
    Certificate(CertifiedLodError),
}

/// Encodes a little-endian certificate proposal. No error scalar is serialized;
/// loading derives it from geometry and complete witness coverage. Encoding is
/// not certification; semantic validation is mandatory during decoding.
/// # Errors
/// Rejects exhausted limits and counts/triangle IDs outside the u32 wire format.
pub fn encode_lod_archive(
    positions: &[[f32; 3]],
    base: &[u32],
    variants: &[CertifiedLodSubdivisionVariant],
    limits: LodArchiveLimits,
) -> Result<Vec<u8>, LodArchiveError> {
    admit(positions.len(), limits.positions)?;
    admit(
        variants
            .len()
            .checked_add(1)
            .ok_or(LodArchiveError::BudgetExceeded)?,
        limits.levels,
    )?;
    let mut writer = Writer {
        bytes: Vec::new(),
        limit: limits.bytes,
    };
    writer.push(MAGIC)?;
    writer.count(positions.len())?;
    for point in positions {
        for value in point {
            writer.integer(value.to_bits())?;
        }
    }
    let mut indices = 0;
    writer.indices(base, &mut indices, limits.indices)?;
    writer.count(variants.len())?;
    let mut cells = 0;
    for variant in variants {
        writer.indices(&variant.indices, &mut indices, limits.indices)?;
        writer.witnesses(&variant.source_to_variant, &mut cells, limits.cells)?;
        writer.witnesses(&variant.variant_to_source, &mut cells, limits.cells)?;
    }
    Ok(writer.bytes)
}

/// Encodes a little-endian morph-aware certificate proposal (`VOXYMCD1`).
///
/// Geometry and witness bytes reuse the static archive layout; a bounded morph
/// section appends target names, per-target `|weight|` bounds and additive
/// position/normal deltas in the shared source vertex order. No error scalar or
/// certified envelope is serialized. Decoding derives the static and morph-aware
/// bounds from geometry, witnesses and delta streams; encoding is not
/// certification.
/// # Errors
/// Rejects invalid morph targets, exhausted limits and counts outside the u32
/// wire format.
pub fn encode_morph_lod_archive(
    positions: &[[f32; 3]],
    base: &[u32],
    variants: &[CertifiedLodSubdivisionVariant],
    morph: &[CertifiedMorphTarget],
    limits: MorphLodArchiveLimits,
) -> Result<Vec<u8>, LodArchiveError> {
    crate::certified_lod::validate_morph_targets(positions, morph)
        .map_err(|_| LodArchiveError::InvalidFormat)?;
    admit(positions.len(), limits.positions)?;
    admit(
        variants
            .len()
            .checked_add(1)
            .ok_or(LodArchiveError::BudgetExceeded)?,
        limits.levels,
    )?;
    admit(morph.len(), limits.morphs)?;
    let mut writer = Writer {
        bytes: Vec::new(),
        limit: limits.bytes,
    };
    writer.push(MORPH_MAGIC)?;
    writer.count(positions.len())?;
    for point in positions {
        for value in point {
            writer.integer(value.to_bits())?;
        }
    }
    let mut indices = 0;
    writer.indices(base, &mut indices, limits.indices)?;
    writer.count(variants.len())?;
    let mut cells = 0;
    for variant in variants {
        writer.indices(&variant.indices, &mut indices, limits.indices)?;
        writer.witnesses(&variant.source_to_variant, &mut cells, limits.cells)?;
        writer.witnesses(&variant.variant_to_source, &mut cells, limits.cells)?;
    }
    writer.count(morph.len())?;
    let mut vectors = 0;
    for target in morph {
        let name = target.name.as_bytes();
        if name.is_empty() || name.len() > MAX_MORPH_TARGET_NAME_BYTES {
            return Err(LodArchiveError::InvalidFormat);
        }
        writer.count(name.len())?;
        writer.push(name)?;
        writer.integer(target.max_abs_weight.to_bits())?;
        let mut flags = 0_u8;
        if target.positions.is_some() {
            flags |= 1;
        }
        if target.normals.is_some() {
            flags |= 2;
        }
        writer.push(&[flags])?;
        for stream in [target.positions.as_deref(), target.normals.as_deref()] {
            let Some(stream) = stream else { continue };
            charge(&mut vectors, stream.len(), limits.morph_vectors)?;
            if stream.len() != positions.len() {
                return Err(LodArchiveError::InvalidFormat);
            }
            writer.count(stream.len())?;
            for point in stream {
                for value in point {
                    writer.integer(value.to_bits())?;
                }
            }
        }
    }
    Ok(writer.bytes)
}

/// Encodes a morph-aware archive from an immutable model morph source and its
/// schema/bounds. `names` and `max_abs_weights` are in target order. This is the
/// producer-side counterpart of [`decode_skinned_morph_lod_archive`].
/// # Errors
/// Rejects a mismatched mesh/morph source, malformed schema/bounds or exhausted
/// limits.
pub fn encode_skinned_morph_lod_archive(
    mesh: &SkinnedMesh,
    morph: &SkinnedMorphMesh,
    names: &[Arc<str>],
    max_abs_weights: &[f32],
    variants: &[CertifiedLodSubdivisionVariant],
    limits: MorphLodArchiveLimits,
) -> Result<Vec<u8>, LodArchiveError> {
    let targets = morph.targets();
    if names.len() != targets.len() || max_abs_weights.len() != targets.len() {
        return Err(LodArchiveError::InvalidFormat);
    }
    if morph.mesh().vertices() != mesh.vertices()
        || morph.mesh().indices() != mesh.indices()
        || morph.mesh().joint_count() != mesh.joint_count()
    {
        return Err(LodArchiveError::InvalidFormat);
    }
    let positions: Vec<_> = mesh
        .vertices()
        .iter()
        .map(|vertex| vertex.position)
        .collect();
    let morph: Vec<_> = targets
        .iter()
        .zip(names)
        .zip(max_abs_weights)
        .map(|((target, name), bound)| CertifiedMorphTarget {
            name: Arc::clone(name),
            positions: target.positions.clone(),
            normals: target.normals.clone(),
            max_abs_weight: *bound,
        })
        .collect();
    encode_morph_lod_archive(&positions, mesh.indices(), variants, &morph, limits)
}

/// Loads bounded data and re-verifies geometry before publishing an immutable set.
/// Payload lengths are checked before allocation, counts are cumulative, and
/// trailing bytes/version mismatches reject. No stored optimizer/error claim is trusted.
/// # Errors
/// Rejects invalid/truncated payloads, exhausted limits and failed geometry proofs.
pub fn decode_lod_archive(
    bytes: &[u8],
    limits: LodArchiveLimits,
) -> Result<CertifiedLodIndexSet, LodArchiveError> {
    let proposal = decode_proposal(bytes, limits)?;
    CertifiedLodIndexSet::new_subdivided(proposal.positions, proposal.base, proposal.variants)
        .map_err(LodArchiveError::Certificate)
}

/// Loads bounded morph archive data and re-verifies geometry and the morph-aware
/// envelope under the declared weight bounds. Morph target names, bounds and
/// delta streams are validated before certification; trailing bytes, legacy
/// magic and forged counts reject. No stored error claim is trusted.
/// # Errors
/// Rejects invalid/truncated payloads, exhausted limits, malformed morph data
/// and failed geometry or morph certificates.
pub fn decode_morph_lod_archive(
    bytes: &[u8],
    limits: MorphLodArchiveLimits,
) -> Result<CertifiedLodIndexSet, LodArchiveError> {
    let proposal = decode_morph_proposal(bytes, limits)?;
    CertifiedLodIndexSet::new_subdivided_morph(
        proposal.positions,
        proposal.base,
        proposal.variants,
        proposal.morph,
    )
    .map_err(LodArchiveError::Certificate)
}

struct Proposal {
    positions: Vec<[f32; 3]>,
    base: Vec<u32>,
    variants: Vec<CertifiedLodSubdivisionVariant>,
}
struct MorphProposal {
    positions: Vec<[f32; 3]>,
    base: Vec<u32>,
    variants: Vec<CertifiedLodSubdivisionVariant>,
    morph: Vec<CertifiedMorphTarget>,
}

fn decode_proposal(bytes: &[u8], limits: LodArchiveLimits) -> Result<Proposal, LodArchiveError> {
    admit(bytes.len(), limits.bytes)?;
    admit(1, limits.levels)?;
    let mut reader = Reader { bytes, cursor: 0 };
    if reader.take(8)? != MAGIC {
        return Err(LodArchiveError::InvalidFormat);
    }
    let (positions, base, variants) = read_core(&mut reader, limits)?;
    if reader.cursor != bytes.len() {
        return Err(LodArchiveError::InvalidFormat);
    }
    Ok(Proposal {
        positions,
        base,
        variants,
    })
}

fn read_core(
    reader: &mut Reader<'_>,
    limits: LodArchiveLimits,
) -> Result<(Vec<[f32; 3]>, Vec<u32>, Vec<CertifiedLodSubdivisionVariant>), LodArchiveError> {
    let count = reader.count(12, &mut 0, limits.positions)?;
    let positions = (0..count)
        .map(|_| {
            Ok([
                f32::from_bits(reader.integer()?),
                f32::from_bits(reader.integer()?),
                f32::from_bits(reader.integer()?),
            ])
        })
        .collect::<Result<Vec<_>, LodArchiveError>>()?;
    let mut indices = 0;
    let base = reader.indices(&mut indices, limits.indices)?;
    let count = reader.count(12, &mut 0, limits.levels - 1)?;
    let mut cells = 0;
    let variants = (0..count)
        .map(|_| {
            let variant = reader.indices(&mut indices, limits.indices)?;
            let forward = reader.witnesses(base.len() / 3, &mut cells, limits.cells)?;
            let reverse = reader.witnesses(variant.len() / 3, &mut cells, limits.cells)?;
            Ok(CertifiedLodSubdivisionVariant {
                indices: variant,
                source_to_variant: forward,
                variant_to_source: reverse,
            })
        })
        .collect::<Result<Vec<_>, LodArchiveError>>()?;
    Ok((positions, base, variants))
}

fn decode_morph_proposal(
    bytes: &[u8],
    limits: MorphLodArchiveLimits,
) -> Result<MorphProposal, LodArchiveError> {
    admit(bytes.len(), limits.bytes)?;
    admit(1, limits.levels)?;
    let mut reader = Reader { bytes, cursor: 0 };
    if reader.take(8)? != MORPH_MAGIC {
        return Err(LodArchiveError::InvalidFormat);
    }
    let (positions, base, variants) = read_core(&mut reader, limits.core())?;
    let count = reader.count(9, &mut 0, limits.morphs)?;
    if count == 0 || count > crate::MAX_MORPH_TARGETS {
        return Err(LodArchiveError::InvalidFormat);
    }
    let vertex_count = positions.len();
    let mut vectors = 0;
    let mut morph = Vec::with_capacity(count);
    let mut names: Vec<Arc<str>> = Vec::with_capacity(count);
    for _ in 0..count {
        let name_len =
            usize::try_from(reader.integer()?).map_err(|_| LodArchiveError::InvalidFormat)?;
        if name_len == 0 || name_len > MAX_MORPH_TARGET_NAME_BYTES {
            return Err(LodArchiveError::InvalidFormat);
        }
        let name = std::str::from_utf8(reader.take(name_len)?)
            .map_err(|_| LodArchiveError::InvalidFormat)?;
        if names.iter().any(|existing| existing.as_ref() == name) {
            return Err(LodArchiveError::InvalidFormat);
        }
        let name: Arc<str> = Arc::from(name);
        names.push(Arc::clone(&name));
        let max_abs_weight = f32::from_bits(reader.integer()?);
        if !max_abs_weight.is_finite() || max_abs_weight < 0.0 {
            return Err(LodArchiveError::InvalidFormat);
        }
        let flags = reader.take(1)?[0];
        if flags == 0 || flags & !3 != 0 {
            return Err(LodArchiveError::InvalidFormat);
        }
        let mut read_stream = |present: bool| -> Result<Option<Vec<[f32; 3]>>, LodArchiveError> {
            if !present {
                return Ok(None);
            }
            let stream_count = reader.count(12, &mut vectors, limits.morph_vectors)?;
            if stream_count != vertex_count {
                return Err(LodArchiveError::InvalidFormat);
            }
            let stream = (0..stream_count)
                .map(|_| {
                    Ok([
                        f32::from_bits(reader.integer()?),
                        f32::from_bits(reader.integer()?),
                        f32::from_bits(reader.integer()?),
                    ])
                })
                .collect::<Result<Vec<_>, LodArchiveError>>()?;
            if stream.iter().flatten().any(|value| !value.is_finite()) {
                return Err(LodArchiveError::InvalidFormat);
            }
            Ok(Some(stream))
        };
        let positions_stream = read_stream(flags & 1 != 0)?;
        let normals_stream = read_stream(flags & 2 != 0)?;
        morph.push(CertifiedMorphTarget {
            name,
            positions: positions_stream,
            normals: normals_stream,
            max_abs_weight,
        });
    }
    if reader.cursor != bytes.len() {
        return Err(LodArchiveError::InvalidFormat);
    }
    Ok(MorphProposal {
        positions,
        base,
        variants,
        morph,
    })
}

#[derive(Debug, thiserror::Error)]
#[error("skeletal LOD archive error: {self:?}")]
pub enum SkinnedLodArchiveError {
    Archive(LodArchiveError),
    SourceMismatch,
    Quality(crate::SkinnedLodError),
}

/// Uses the same bounded archive parser, retaining verified coverage for future
/// poses. Exact rest-position bits and base indices must match the skeletal mesh.
/// # Errors
/// Rejects archive quotas/format/proof failures or source identity mismatch.
pub fn decode_skinned_lod_archive(
    mesh: std::sync::Arc<crate::SkinnedMesh>,
    bytes: &[u8],
    limits: LodArchiveLimits,
) -> Result<crate::SkinnedLodMesh, SkinnedLodArchiveError> {
    let proposal = decode_proposal(bytes, limits).map_err(SkinnedLodArchiveError::Archive)?;
    if proposal.positions.len() != mesh.vertices().len()
        || proposal.base != mesh.indices()
        || proposal
            .positions
            .iter()
            .zip(mesh.vertices())
            .any(|(point, vertex)| point.map(f32::to_bits) != vertex.position.map(f32::to_bits))
    {
        return Err(SkinnedLodArchiveError::SourceMismatch);
    }
    crate::SkinnedLodMesh::new_subdivided(mesh, proposal.variants)
        .map_err(SkinnedLodArchiveError::Quality)
}

/// Loads a `VOXYMCD1` morph archive and binds it to an immutable model mesh and
/// morph source. Exact rest-position bits, base indices and every morph target
/// name, delta bit pattern and presence flag must match the model; a mismatched
/// schema/source rejects instead of silently mixing morph bases. The decoder
/// re-verifies geometry and the morph-aware envelope itself; the archive carries
/// no trusted error value. Legacy `VOXYLCD1` archives reject here and must use
/// [`decode_skinned_lod_archive`].
/// # Errors
/// Rejects archive quotas/format/proof failures, malformed morph data or source
/// identity/schema mismatch.
pub fn decode_skinned_morph_lod_archive(
    mesh: std::sync::Arc<SkinnedMesh>,
    morph: Arc<SkinnedMorphMesh>,
    names: &[Arc<str>],
    bytes: &[u8],
    limits: MorphLodArchiveLimits,
) -> Result<SkinnedLodMesh, SkinnedLodArchiveError> {
    let proposal = decode_morph_proposal(bytes, limits).map_err(SkinnedLodArchiveError::Archive)?;
    if proposal.positions.len() != mesh.vertices().len()
        || proposal.base != mesh.indices()
        || proposal
            .positions
            .iter()
            .zip(mesh.vertices())
            .any(|(point, vertex)| point.map(f32::to_bits) != vertex.position.map(f32::to_bits))
        || morph.mesh().vertices() != mesh.vertices()
        || morph.mesh().indices() != mesh.indices()
        || morph.mesh().joint_count() != mesh.joint_count()
    {
        return Err(SkinnedLodArchiveError::SourceMismatch);
    }
    let targets = morph.targets();
    if proposal.morph.len() != targets.len() || proposal.morph.len() != names.len() {
        return Err(SkinnedLodArchiveError::SourceMismatch);
    }
    for ((certified, modeled), name) in proposal.morph.iter().zip(targets).zip(names) {
        if certified.name != *name
            || !stream_bits_equal(certified.positions.as_deref(), modeled.positions.as_deref())
            || !stream_bits_equal(certified.normals.as_deref(), modeled.normals.as_deref())
        {
            return Err(SkinnedLodArchiveError::SourceMismatch);
        }
    }
    SkinnedLodMesh::from_archive_subdivided(mesh, proposal.variants, proposal.morph, morph)
        .map_err(SkinnedLodArchiveError::Quality)
}

fn stream_bits_equal(left: Option<&[[f32; 3]]>, right: Option<&[[f32; 3]]>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits))
        }
        _ => false,
    }
}

fn admit(count: usize, limit: usize) -> Result<(), LodArchiveError> {
    if count > limit {
        Err(LodArchiveError::BudgetExceeded)
    } else {
        Ok(())
    }
}
fn charge(total: &mut usize, count: usize, limit: usize) -> Result<(), LodArchiveError> {
    let next = total
        .checked_add(count)
        .ok_or(LodArchiveError::BudgetExceeded)?;
    admit(next, limit)?;
    *total = next;
    Ok(())
}
struct Writer {
    bytes: Vec<u8>,
    limit: usize,
}
impl Writer {
    fn push(&mut self, bytes: &[u8]) -> Result<(), LodArchiveError> {
        admit(
            self.bytes
                .len()
                .checked_add(bytes.len())
                .ok_or(LodArchiveError::BudgetExceeded)?,
            self.limit,
        )?;
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
    fn integer(&mut self, value: u32) -> Result<(), LodArchiveError> {
        self.push(&value.to_le_bytes())
    }
    fn count(&mut self, value: usize) -> Result<(), LodArchiveError> {
        self.integer(u32::try_from(value).map_err(|_| LodArchiveError::InvalidFormat)?)
    }
    fn indices(
        &mut self,
        indices: &[u32],
        total: &mut usize,
        limit: usize,
    ) -> Result<(), LodArchiveError> {
        charge(total, indices.len(), limit)?;
        self.count(indices.len())?;
        for index in indices {
            self.integer(*index)?;
        }
        Ok(())
    }
    fn witnesses(
        &mut self,
        witnesses: &[LodSubdivisionWitness],
        total: &mut usize,
        limit: usize,
    ) -> Result<(), LodArchiveError> {
        self.count(witnesses.len())?;
        for witness in witnesses {
            charge(total, witness.cells.len(), limit)?;
            self.push(&[witness.depth])?;
            self.count(witness.cells.len())?;
            for cell in &witness.cells {
                self.count(cell.target_triangle)?;
                for weights in cell.weights {
                    for weight in weights {
                        self.integer(weight)?;
                    }
                }
            }
        }
        Ok(())
    }
}
struct Reader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}
impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], LodArchiveError> {
        let end = self
            .cursor
            .checked_add(count)
            .ok_or(LodArchiveError::InvalidFormat)?;
        let result = self
            .bytes
            .get(self.cursor..end)
            .ok_or(LodArchiveError::InvalidFormat)?;
        self.cursor = end;
        Ok(result)
    }
    fn integer(&mut self) -> Result<u32, LodArchiveError> {
        Ok(u32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| LodArchiveError::InvalidFormat)?,
        ))
    }
    fn count(
        &mut self,
        minimum_bytes: usize,
        total: &mut usize,
        limit: usize,
    ) -> Result<usize, LodArchiveError> {
        let count = usize::try_from(self.integer()?).map_err(|_| LodArchiveError::InvalidFormat)?;
        charge(total, count, limit)?;
        let bytes = count
            .checked_mul(minimum_bytes)
            .ok_or(LodArchiveError::InvalidFormat)?;
        if bytes > self.bytes.len() - self.cursor {
            return Err(LodArchiveError::InvalidFormat);
        }
        Ok(count)
    }
    fn indices(&mut self, total: &mut usize, limit: usize) -> Result<Vec<u32>, LodArchiveError> {
        let count = self.count(4, total, limit)?;
        (0..count).map(|_| self.integer()).collect()
    }
    fn witnesses(
        &mut self,
        expected: usize,
        total: &mut usize,
        limit: usize,
    ) -> Result<Vec<LodSubdivisionWitness>, LodArchiveError> {
        let count = self.count(5, &mut 0, expected)?;
        if count != expected {
            return Err(LodArchiveError::InvalidFormat);
        }
        (0..count)
            .map(|_| {
                let depth = self.take(1)?[0];
                let expected = crate::lod_subdivision::cell_count(depth)
                    .map_err(|_| LodArchiveError::InvalidFormat)?;
                let count = self.count(40, total, limit)?;
                if count != expected {
                    return Err(LodArchiveError::InvalidFormat);
                }
                let cells = (0..count)
                    .map(|_| {
                        let target_triangle = usize::try_from(self.integer()?)
                            .map_err(|_| LodArchiveError::InvalidFormat)?;
                        let mut weights = [[0; 3]; 3];
                        for row in &mut weights {
                            for weight in row {
                                *weight = self.integer()?;
                            }
                        }
                        Ok(LodTriangleWitness {
                            target_triangle,
                            weights,
                        })
                    })
                    .collect::<Result<Vec<_>, LodArchiveError>>()?;
                Ok(LodSubdivisionWitness { depth, cells })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CertifiedLodSubdivisionVariant, LodSurface, SkinnedMorphTarget, SkinnedVertex,
        generate_subdivided_lod_witnesses,
    };
    const LIMITS: LodArchiveLimits = LodArchiveLimits {
        bytes: 4096,
        positions: 3,
        levels: 2,
        indices: 6,
        cells: 2,
    };
    const MORPH_LIMITS: MorphLodArchiveLimits = MorphLodArchiveLimits {
        bytes: 4096,
        positions: 4,
        levels: 2,
        indices: 9,
        cells: 3,
        morphs: 1,
        morph_vectors: 8,
    };
    const MORPH_POSITIONS: [[f32; 3]; 4] =
        [[-1., -1., 0.], [1., -1., 0.], [0., 1., 0.], [0., 0., 0.5]];
    const MORPH_BASE: [u32; 6] = [0, 1, 2, 0, 1, 3];
    const MORPH_COARSE: [u32; 3] = [0, 1, 2];
    fn morph_targets() -> Vec<CertifiedMorphTarget> {
        vec![CertifiedMorphTarget {
            name: Arc::from("node1.weight0"),
            positions: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [0., 0., 4.]]),
            normals: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [1., 0., 0.]]),
            max_abs_weight: 2.0,
        }]
    }
    fn morph_variants() -> Vec<CertifiedLodSubdivisionVariant> {
        let source = LodSurface {
            positions: &MORPH_POSITIONS,
            indices: &MORPH_BASE,
        };
        let approximation = LodSurface {
            positions: &MORPH_POSITIONS,
            indices: &MORPH_COARSE,
        };
        let generated = generate_subdivided_lod_witnesses(source, approximation, 0, 100).unwrap();
        vec![CertifiedLodSubdivisionVariant {
            indices: MORPH_COARSE.to_vec(),
            source_to_variant: generated.source_to_approximation,
            variant_to_source: generated.approximation_to_source,
        }]
    }
    fn morph_archive() -> Vec<u8> {
        encode_morph_lod_archive(
            &MORPH_POSITIONS,
            &MORPH_BASE,
            &morph_variants(),
            &morph_targets(),
            MORPH_LIMITS,
        )
        .unwrap()
    }
    fn morph_skinned_mesh() -> SkinnedMesh {
        let vertices = MORPH_POSITIONS
            .into_iter()
            .enumerate()
            .map(|(index, position)| SkinnedVertex {
                position,
                normal: [0., 0., 1.],
                uv: [0.; 2],
                joints: [u16::from(index == 3), 0, 0, 0],
                weights: [u16::MAX, 0, 0, 0],
            })
            .collect();
        SkinnedMesh::new(vertices, MORPH_BASE.to_vec(), 2).unwrap()
    }
    fn morph_skinned_source(mesh: &SkinnedMesh) -> SkinnedMorphMesh {
        let target = morph_targets().remove(0);
        SkinnedMorphMesh::new(
            Arc::new(mesh.clone()),
            vec![SkinnedMorphTarget {
                positions: target.positions,
                normals: target.normals,
            }],
            usize::MAX,
        )
        .unwrap()
    }
    fn archive() -> Vec<u8> {
        let positions = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        let surface = crate::LodSurface {
            positions: &positions,
            indices: &[0, 1, 2],
        };
        let generated = crate::generate_subdivided_lod_witnesses(surface, surface, 0, 2).unwrap();
        encode_lod_archive(
            &positions,
            surface.indices,
            &[CertifiedLodSubdivisionVariant {
                indices: vec![0, 1, 2],
                source_to_variant: generated.source_to_approximation,
                variant_to_source: generated.approximation_to_source,
            }],
            LIMITS,
        )
        .unwrap()
    }
    #[test]
    fn roundtrip_reverifies_and_preserves_source_bits() {
        let bytes = archive();
        let restored = decode_lod_archive(&bytes, LIMITS).unwrap();
        assert_eq!(
            restored.positions()[1].map(f32::to_bits),
            [1.0_f32.to_bits(), 0, 0]
        );
        assert_eq!(
            restored.indices().levels()[1].object_error.to_bits(),
            0.0_f64.to_bits()
        );
        assert_eq!(restored.indices().indices(1), Some([0, 1, 2].as_slice()));
    }
    #[test]
    fn rejects_truncation_trailing_version_and_forged_counts() {
        let bytes = archive();
        for end in 0..bytes.len() {
            assert!(decode_lod_archive(&bytes[..end], LIMITS).is_err());
        }
        let mut changed = bytes.clone();
        changed.push(0);
        assert!(decode_lod_archive(&changed, LIMITS).is_err());
        changed = bytes.clone();
        changed[7] = b'2';
        assert_eq!(
            decode_lod_archive(&changed, LIMITS).unwrap_err(),
            LodArchiveError::InvalidFormat
        );
        changed = bytes;
        changed[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            decode_lod_archive(&changed, LIMITS).unwrap_err(),
            LodArchiveError::BudgetExceeded
        );
    }
    #[test]
    fn rejects_semantic_corruption_and_cumulative_budget_overruns() {
        let bytes = archive();
        let mut changed = bytes.clone();
        changed[12..16].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        assert!(matches!(
            decode_lod_archive(&changed, LIMITS),
            Err(LodArchiveError::Certificate(_))
        ));
        changed = bytes.clone();
        let end = changed.len();
        changed[end - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(
            decode_lod_archive(&changed, LIMITS),
            Err(LodArchiveError::Certificate(_))
        ));
        for limits in [
            LodArchiveLimits {
                bytes: bytes.len() - 1,
                ..LIMITS
            },
            LodArchiveLimits {
                positions: 2,
                ..LIMITS
            },
            LodArchiveLimits {
                levels: 1,
                ..LIMITS
            },
            LodArchiveLimits {
                indices: 5,
                ..LIMITS
            },
            LodArchiveLimits { cells: 1, ..LIMITS },
        ] {
            assert_eq!(
                decode_lod_archive(&bytes, limits).unwrap_err(),
                LodArchiveError::BudgetExceeded
            );
        }
    }
    #[test]
    fn encoder_and_decoder_enforce_exact_cumulative_limits() {
        let positions = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        let surface = crate::LodSurface {
            positions: &positions,
            indices: &[0, 1, 2],
        };
        let generated = crate::generate_subdivided_lod_witnesses(surface, surface, 0, 2).unwrap();
        let variants = [CertifiedLodSubdivisionVariant {
            indices: vec![0, 1, 2],
            source_to_variant: generated.source_to_approximation,
            variant_to_source: generated.approximation_to_source,
        }];
        let bytes = encode_lod_archive(&positions, surface.indices, &variants, LIMITS).unwrap();
        let exact = LodArchiveLimits {
            bytes: bytes.len(),
            ..LIMITS
        };
        assert!(decode_lod_archive(&bytes, exact).is_ok());
        assert_eq!(
            encode_lod_archive(&positions, surface.indices, &variants, exact).unwrap(),
            bytes
        );
        for blocked in [
            LodArchiveLimits {
                bytes: bytes.len() - 1,
                ..exact
            },
            LodArchiveLimits {
                indices: 5,
                ..exact
            },
            LodArchiveLimits { cells: 1, ..exact },
        ] {
            assert_eq!(
                encode_lod_archive(&positions, surface.indices, &variants, blocked).unwrap_err(),
                LodArchiveError::BudgetExceeded
            );
        }
    }

    #[test]
    fn morph_archive_roundtrip_rederives_envelope_and_keeps_schema() {
        let bytes = morph_archive();
        let restored = decode_morph_lod_archive(&bytes, MORPH_LIMITS).unwrap();
        assert_eq!(
            restored.positions()[3].map(f32::to_bits),
            MORPH_POSITIONS[3].map(f32::to_bits)
        );
        assert_eq!(restored.indices().indices(1), Some(MORPH_COARSE.as_slice()));
        let morph = restored.morph_targets().unwrap();
        assert_eq!(morph.len(), 1);
        assert_eq!(morph[0].name.as_ref(), "node1.weight0");
        assert_eq!(
            morph[0].positions.as_deref(),
            Some(&[[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [0., 0., 4.]][..])
        );
        assert_eq!(morph[0].normals.as_deref().unwrap()[3], [1., 0., 0.]);
        assert_eq!(morph[0].max_abs_weight.to_bits(), 2.0_f32.to_bits());
        // Direct certificate yields the same derived envelope: static lifted
        // corner 0.5 plus weight bound 2 * divergence 4 = 8.5.
        let fields = crate::certified_lod::morph_fields(morph);
        let direct = crate::certify_subdivided_morph_lod_error(
            LodSurface {
                positions: &MORPH_POSITIONS,
                indices: &MORPH_BASE,
            },
            LodSurface {
                positions: &MORPH_POSITIONS,
                indices: &MORPH_COARSE,
            },
            &morph_variants()[0].source_to_variant,
            &morph_variants()[0].variant_to_source,
            &fields,
        )
        .unwrap();
        assert!((direct.morph_error - 8.5).abs() < 1e-9, "{direct:?}");
        assert_eq!(
            restored.indices().levels()[1].object_error.to_bits(),
            direct.morph_error.to_bits()
        );
        assert_eq!(restored.indices().levels()[0].object_error, 0.0);
    }

    #[test]
    fn morph_archive_rejects_tampering_trailing_legacy_and_budgets() {
        let bytes = morph_archive();
        for end in 0..bytes.len() {
            assert!(decode_morph_lod_archive(&bytes[..end], MORPH_LIMITS).is_err());
        }
        let mut changed = bytes.clone();
        changed.push(0);
        assert_eq!(
            decode_morph_lod_archive(&changed, MORPH_LIMITS).unwrap_err(),
            LodArchiveError::InvalidFormat
        );
        changed = bytes.clone();
        changed[7] = b'2';
        assert_eq!(
            decode_morph_lod_archive(&changed, MORPH_LIMITS).unwrap_err(),
            LodArchiveError::InvalidFormat
        );
        // Delta tamper: the decoder derives a larger envelope instead of trusting data.
        let delta = 4.0_f32.to_bits().to_le_bytes();
        let offset = bytes
            .windows(4)
            .rposition(|window| window == delta)
            .unwrap();
        changed = bytes.clone();
        changed[offset..offset + 4].copy_from_slice(&8.0_f32.to_bits().to_le_bytes());
        let restored = decode_morph_lod_archive(&changed, MORPH_LIMITS).unwrap();
        assert!(restored.indices().levels()[1].object_error >= 16.0);
        // Nonfinite delta rejects.
        changed = bytes.clone();
        changed[offset..offset + 4].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
        assert_eq!(
            decode_morph_lod_archive(&changed, MORPH_LIMITS).unwrap_err(),
            LodArchiveError::InvalidFormat
        );
        // Negative weight bound rejects.
        let bound = 2.0_f32.to_bits().to_le_bytes();
        let offset = bytes
            .windows(4)
            .rposition(|window| window == bound)
            .unwrap();
        changed = bytes.clone();
        changed[offset..offset + 4].copy_from_slice(&(-1.0_f32).to_bits().to_le_bytes());
        assert_eq!(
            decode_morph_lod_archive(&changed, MORPH_LIMITS).unwrap_err(),
            LodArchiveError::InvalidFormat
        );
        // Legacy and morph archives do not cross-decode.
        assert_eq!(
            decode_morph_lod_archive(&archive(), MORPH_LIMITS).unwrap_err(),
            LodArchiveError::InvalidFormat
        );
        assert_eq!(
            decode_lod_archive(&bytes, LIMITS).unwrap_err(),
            LodArchiveError::InvalidFormat
        );
        for limits in [
            MorphLodArchiveLimits {
                bytes: bytes.len() - 1,
                ..MORPH_LIMITS
            },
            MorphLodArchiveLimits {
                positions: 3,
                ..MORPH_LIMITS
            },
            MorphLodArchiveLimits {
                levels: 1,
                ..MORPH_LIMITS
            },
            MorphLodArchiveLimits {
                indices: 8,
                ..MORPH_LIMITS
            },
            MorphLodArchiveLimits {
                cells: 2,
                ..MORPH_LIMITS
            },
            MorphLodArchiveLimits {
                morphs: 0,
                ..MORPH_LIMITS
            },
            MorphLodArchiveLimits {
                morph_vectors: 7,
                ..MORPH_LIMITS
            },
        ] {
            assert_eq!(
                decode_morph_lod_archive(&bytes, limits).unwrap_err(),
                LodArchiveError::BudgetExceeded
            );
        }
    }

    #[test]
    fn skinned_morph_archive_binds_schema_and_source_bits() {
        let mesh = Arc::new(morph_skinned_mesh());
        let morph = Arc::new(morph_skinned_source(&mesh));
        let names: Vec<Arc<str>> = vec![Arc::from("node1.weight0")];
        let bytes = encode_skinned_morph_lod_archive(
            &mesh,
            &morph,
            &names,
            &[2.0],
            &morph_variants(),
            MORPH_LIMITS,
        )
        .unwrap();
        let source = decode_skinned_morph_lod_archive(
            mesh.clone(),
            morph.clone(),
            &names,
            &bytes,
            MORPH_LIMITS,
        )
        .unwrap();
        assert_eq!(
            source.morph_targets().unwrap()[0].name.as_ref(),
            "node1.weight0"
        );
        assert_eq!(source.morph_weight_bounds(), Some(&[2.0_f32][..]));
        // Schema names, delta basis and mesh identity are all bound.
        let wrong_name: Vec<Arc<str>> = vec![Arc::from("node1.weight1")];
        assert!(matches!(
            decode_skinned_morph_lod_archive(
                mesh.clone(),
                morph.clone(),
                &wrong_name,
                &bytes,
                MORPH_LIMITS
            ),
            Err(SkinnedLodArchiveError::SourceMismatch)
        ));
        let other = Arc::new(
            SkinnedMorphMesh::new(
                mesh.clone(),
                vec![SkinnedMorphTarget {
                    positions: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [0., 0., 5.]]),
                    normals: Some(vec![[0., 0., 0.], [0., 0., 0.], [0., 0., 0.], [1., 0., 0.]]),
                }],
                usize::MAX,
            )
            .unwrap(),
        );
        assert!(matches!(
            decode_skinned_morph_lod_archive(mesh.clone(), other, &names, &bytes, MORPH_LIMITS),
            Err(SkinnedLodArchiveError::SourceMismatch)
        ));
        let mut changed = morph_skinned_mesh();
        let mut vertices = changed.vertices().to_vec();
        vertices[3].position[2] = 0.75;
        changed = SkinnedMesh::new(vertices, MORPH_BASE.to_vec(), 2).unwrap();
        assert!(matches!(
            decode_skinned_morph_lod_archive(
                Arc::new(changed),
                morph.clone(),
                &names,
                &bytes,
                MORPH_LIMITS
            ),
            Err(SkinnedLodArchiveError::SourceMismatch)
        ));
        // A legacy static archive cannot bind to a morph source.
        let legacy = archive();
        assert!(matches!(
            decode_skinned_morph_lod_archive(mesh.clone(), morph, &names, &legacy, MORPH_LIMITS),
            Err(SkinnedLodArchiveError::Archive(
                LodArchiveError::InvalidFormat
            ))
        ));
    }
}
