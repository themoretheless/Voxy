//! Greedy far-LOD meshing for hierarchical macro chunks with boundary skirts.
//!
//! The input is one coarse $32^3$ macro volume plus optional 26-neighbor macro volumes
//! sampled from the same LOD level. Faces are classified with the canonical
//! [`classify_directed_face`] rules, so material ids, occlusion, cutout/translucent layers
//! and translucent interface groups match near-chunk meshing. Output is an ordinary
//! [`ChunkMesh`] whose quad origins and extents are **macro cells**, not world blocks;
//! the renderer scales them by the macro chunk's cell size (`2^lod` blocks).
//!
//! # Skirts
//!
//! A skirt is a vertical quad hanging on the outer boundary plane (`x = 0`, `x = 32`,
//! `z = 0` or `z = 32`) below an exposed top surface. Skirts hide T-junction cracks along
//! greedy quad edges and height mismatches between adjacent **same-LOD** macro chunks.
//! They are emitted only where the boundary side face was culled because the neighboring
//! same-LOD macro cell is solid (or shares the translucent interface group) **and** the
//! boundary cell's top face is exposed, so a skirt never duplicates a regular face and
//! never pokes out of a cliff. The curtain extends down at most `skirt_depth` coarse
//! cells, clipped to contiguous culled cells and to the bottom of the macro volume. This
//! keeps skirts duplicate-free and contained in `[0, 32]` quad coordinates, so they pack
//! into the same [`crate::PackedQuad64`] bounds as near-chunk quads.
//!
//! # Stitching skirts at LOD seams and cutouts
//!
//! `MacroMeshingInput::seam_sides` enables deterministic **stitching curtains** on macro
//! outer boundaries (`[NegX, PosX, NegZ, PosZ]` depths). `MacroMeshingInput::cutout` is the
//! bitmask of cells removed by near/inner cutouts; any top-exposed solid cell horizontally
//! adjacent to a masked cell is a cutout boundary edge. On stitched sides/cutout edges the
//! mesher emits a curtain hanging from the exposed top edge down `seam_sides[side]` coarse
//! cells on the boundary plane, using the top cell's face material/layer, and **suppresses
//! the regular wall faces the curtain covers**. Because the curtain replaces those faces,
//! the wall remains gap-free and duplicate-free (curtains below an overhang hang into air,
//! closing the step). Inner/outer LOD seams and the near/far cutout therefore carry
//! explicit stitching skirts even when the inner surface is above or below the outer macro
//! surface; different LOD layers still never share neighbor lookups, so the opposing walls
//! meet at the seam plane with opposite normals.
//!
//! Lighting is not carried by a macro mesh. The far renderer approximates sun and sky
//! illumination; ambient occlusion is still computed from the coarse neighborhood.

use std::num::NonZeroU8;

use voxy_core::CancelToken;
use voxy_world::{
    BlockRegistry, BlockStateId, MACRO_EDGE, MACRO_MASK_WORDS, MACRO_SKIRT_DEPTH, MacroCellMask,
    MacroCells, MaterialId, Occlusion, RenderKind, Sample,
};

use crate::classify::{FaceDecision, classify_directed_face};
use crate::greedy::{finish_mesh, quad_diagonal_for_ao, vertex_ao_level};
use crate::types::{
    ChunkMesh, FaceDir, MAX_DIRECTED_FACES, MeshError, Quad, QuadDiagonal, RenderLayer,
};

type MacroFace = (MaterialId, RenderLayer, [u8; 4]);
type MacroFaceMask = [Option<MacroFace>; 1024];

/// Input for one macro chunk's greedy mesh.
///
/// `neighbors` uses the canonical 26-entry halo order (`dy`, then `dz`, then `dx`, each from
/// `-1` to `1` with the zero offset omitted), matching [`crate::HALO_OFFSETS`]. Missing
/// neighbors read as air, which emits closed boundary faces instead of culling them.
#[derive(Clone, Copy)]
pub struct MacroMeshingInput<'a> {
    pub center: &'a MacroCells,
    pub neighbors: [Option<&'a MacroCells>; 26],
    pub registry: &'a BlockRegistry,
    /// Coarse cells below an exposed top boundary that a skirt may cover. `0` disables
    /// skirts; [`MACRO_SKIRT_DEPTH`] is the intended default.
    pub skirt_depth: u8,
    /// Stitching-skirt depth per stitched outer side, ordered `[NegX, PosX, NegZ, PosZ]`.
    /// A non-zero entry emits a hanging curtain from every exposed top boundary edge on
    /// that side and replaces the regular side faces the curtain covers. Runtime windows
    /// set this on all four sides so inner/outer LOD seams and near-cutout boundaries carry
    /// stitching skirts; `[0; 4]` preserves the pure same-LOD behavior.
    pub seam_sides: [u8; 4],
    /// Optional bitmask of cells removed by the near/inner cutout. A top-exposed solid cell
    /// horizontally adjacent to a masked cell is a cutout boundary edge; when the matching
    /// `seam_sides` entry is non-zero it emits a stitching skirt on the cutout plane and
    /// suppresses the regular wall faces the curtain covers.
    pub cutout: Option<&'a MacroCellMask>,
}

impl std::fmt::Debug for MacroMeshingInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MacroMeshingInput")
            .field(
                "neighbors",
                &self.neighbors.iter().filter(|n| n.is_some()).count(),
            )
            .field("skirt_depth", &self.skirt_depth)
            .finish_non_exhaustive()
    }
}

impl<'a> MacroMeshingInput<'a> {
    /// Convenience constructor for a macro chunk with no loaded neighbors and default skirts.
    #[must_use]
    pub fn isolated(center: &'a MacroCells, registry: &'a BlockRegistry) -> Self {
        Self {
            center,
            neighbors: [None; 26],
            registry,
            skirt_depth: MACRO_SKIRT_DEPTH,
            seam_sides: [0; 4],
            cutout: None,
        }
    }
}

struct MacroGrid<'a, 'b> {
    input: &'a MacroMeshingInput<'b>,
}

impl MacroGrid<'_, '_> {
    #[inline]
    fn index(x: usize, y: usize, z: usize) -> usize {
        x + MACRO_EDGE * (z + MACRO_EDGE * y)
    }

    /// Samples a macro cell in `-1..=32` per axis, wrapping into the matching halo neighbor.
    fn block(&self, x: i32, y: i32, z: i32) -> BlockStateId {
        let edge = MACRO_EDGE as i32;
        let ox = (x >= edge) as i32 - (x < 0) as i32;
        let oy = (y >= edge) as i32 - (y < 0) as i32;
        let oz = (z >= edge) as i32 - (z < 0) as i32;
        let lx = x.rem_euclid(MACRO_EDGE as i32) as usize;
        let ly = y.rem_euclid(MACRO_EDGE as i32) as usize;
        let lz = z.rem_euclid(MACRO_EDGE as i32) as usize;
        let index = Self::index(lx, ly, lz);
        if ox == 0 && oy == 0 && oz == 0 {
            return self.input.center[index];
        }
        let raw = ((oy + 1) * 9 + (oz + 1) * 3 + (ox + 1)) as usize;
        let halo = if raw < 13 { raw } else { raw - 1 };
        self.input.neighbors[halo].map_or(BlockStateId::AIR, |cells| cells[index])
    }

    #[inline]
    fn full_cube(&self, x: i32, y: i32, z: i32) -> bool {
        self.input
            .registry
            .get(self.block(x, y, z))
            .is_some_and(|def| def.occlusion == Occlusion::FullCube)
    }

    fn emits(&self, cell: [i32; 3], face: FaceDir) -> Option<(MaterialId, RenderLayer)> {
        let source = self.block(cell[0], cell[1], cell[2]);
        let normal = face.normal();
        let neighbor = self.block(
            cell[0] + i32::from(normal[0]),
            cell[1] + i32::from(normal[1]),
            cell[2] + i32::from(normal[2]),
        );
        match classify_directed_face(source, &Sample::Loaded(neighbor), face, self.input.registry) {
            FaceDecision::Emit { material, layer } => Some((material, layer)),
            FaceDecision::Skip => None,
        }
    }

    /// Ambient occlusion around the air cell in front of `cell`, matching near-chunk AO.
    fn face_ao(&self, cell: [i32; 3], face: FaceDir) -> [u8; 4] {
        let (normal_axis, u_axis, v_axis) = face.axes();
        let mut air = cell;
        air[normal_axis] += if face.positive() { 1 } else { -1 };
        let occ = |du: i32, dv: i32| {
            let mut p = air;
            p[u_axis] += du;
            p[v_axis] += dv;
            self.full_cube(p[0], p[1], p[2])
        };
        let n_u0 = occ(-1, 0);
        let n_u1 = occ(1, 0);
        let n_v0 = occ(0, -1);
        let n_v1 = occ(0, 1);
        [
            vertex_ao_level(n_u0, n_v0, occ(-1, -1)),
            vertex_ao_level(n_u1, n_v0, occ(1, -1)),
            vertex_ao_level(n_u1, n_v1, occ(1, 1)),
            vertex_ao_level(n_u0, n_v1, occ(-1, 1)),
        ]
    }
}

/// Builds a deterministic greedy far mesh for one macro chunk, including outer-edge skirts.
///
/// # Errors
///
/// Returns [`MeshError::Cancelled`] when cancellation is observed and
/// [`MeshError::OutputLimit`] if more than [`MAX_DIRECTED_FACES`] quads would be produced.
pub fn build_macro_mesh(
    input: &MacroMeshingInput<'_>,
    cancel: &CancelToken,
) -> Result<ChunkMesh, MeshError> {
    if cancel.is_cancelled() {
        return Err(MeshError::Cancelled);
    }
    let grid = MacroGrid { input };
    let stitch = plan_stitching(&grid, input.seam_sides, input.cutout)?;
    let mut quads = Vec::new();
    let mut mask: MacroFaceMask = [None; 1024];
    for face in FaceDir::ALL {
        let (normal_axis, u_axis, v_axis) = face.axes();
        let side = side_index(face);
        for slice in 0..MACRO_EDGE as u8 {
            if cancel.is_cancelled() {
                return Err(MeshError::Cancelled);
            }
            mask.fill(None);
            let mut any = false;
            for v in 0..MACRO_EDGE as u8 {
                for u in 0..MACRO_EDGE as u8 {
                    let mut cell = [0_i32; 3];
                    cell[normal_axis] = i32::from(slice);
                    cell[u_axis] = i32::from(u);
                    cell[v_axis] = i32::from(v);
                    if let Some(side) = side {
                        let index =
                            MacroGrid::index(cell[0] as usize, cell[1] as usize, cell[2] as usize);
                        if stitch.is_suppressed(side, index) {
                            continue;
                        }
                    }
                    if let Some((material, layer)) = grid.emits(cell, face) {
                        let ao = grid.face_ao(cell, face);
                        mask[usize::from(v) * MACRO_EDGE + usize::from(u)] =
                            Some((material, layer, ao));
                        any = true;
                    }
                }
            }
            if any {
                merge_macro_mask(&mut mask, face, slice, &mut quads)?;
            }
        }
    }
    for quad in stitch.curtains {
        if quads.len() == MAX_DIRECTED_FACES {
            return Err(MeshError::OutputLimit);
        }
        quads.push(quad);
    }
    push_skirt_quads(&grid, input.skirt_depth, input.seam_sides, &mut quads)?;
    Ok(finish_mesh(quads))
}

const SIDE_FACES: [FaceDir; 4] = [FaceDir::NegX, FaceDir::PosX, FaceDir::NegZ, FaceDir::PosZ];

fn side_index(face: FaceDir) -> Option<usize> {
    SIDE_FACES.iter().position(|candidate| *candidate == face)
}

fn set_suppressed(suppress: &mut [u64], side: usize, index: usize) {
    suppress[side * MACRO_MASK_WORDS + index / 64] |= 1_u64 << (index % 64);
}

struct StitchPlan {
    suppress: Vec<u64>,
    curtains: Vec<Quad>,
}

impl StitchPlan {
    fn is_suppressed(&self, side: usize, cell_index: usize) -> bool {
        (self.suppress[side * MACRO_MASK_WORDS + cell_index / 64] >> (cell_index % 64)) & 1 != 0
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "seam and cutout curtain planning shares one deterministic boundary scan"
)]
fn plan_stitching(
    grid: &MacroGrid<'_, '_>,
    seam_sides: [u8; 4],
    cutout: Option<&MacroCellMask>,
) -> Result<StitchPlan, MeshError> {
    let mut suppress = vec![0_u64; 4 * MACRO_MASK_WORDS];
    let mut curtains = Vec::new();
    // Macro outer seam sides: stitch every exposed top edge on a stitched boundary side.
    for (side, &face) in SIDE_FACES.iter().enumerate() {
        let depth = i32::from(seam_sides[side]);
        if depth == 0 {
            continue;
        }
        let (normal_axis, u_axis, v_axis) = face.axes();
        let boundary = i32::from(face.positive()) * (MACRO_EDGE as i32 - 1);
        let plane = u8::from(face.positive()) * MACRO_EDGE as u8;
        for u in 0..MACRO_EDGE as i32 {
            let mut top_cell = None;
            for y in (0..MACRO_EDGE as i32).rev() {
                let mut cell = [0_i32; 3];
                cell[normal_axis] = boundary;
                cell[u_axis] = u;
                cell[v_axis] = y;
                if grid.emits(cell, FaceDir::PosY).is_some() {
                    top_cell = Some((cell, y));
                    break;
                }
            }
            let Some((cell, y)) = top_cell else {
                continue;
            };
            let top = y + 1;
            let bottom = (top - depth).max(0);
            if bottom >= top {
                continue;
            }
            let (material, layer) = source_material(grid, cell, face);
            for yy in bottom..top {
                let mut suppressed_cell = [0_i32; 3];
                suppressed_cell[normal_axis] = boundary;
                suppressed_cell[u_axis] = u;
                suppressed_cell[v_axis] = yy;
                let index = MacroGrid::index(
                    suppressed_cell[0] as usize,
                    suppressed_cell[1] as usize,
                    suppressed_cell[2] as usize,
                );
                set_suppressed(&mut suppress, side, index);
            }
            curtains.push(curtain_quad(
                face,
                plane,
                u as u8,
                bottom as u8,
                top as u8,
                material,
                layer,
            )?);
        }
    }
    // Cutout boundary: top-exposed solid cells adjacent to masked cells.
    if let Some(mask) = cutout {
        let masked = |x: usize, y: usize, z: usize| -> bool {
            let index = MacroGrid::index(x, y, z);
            (mask[index / 64] >> (index % 64)) & 1 != 0
        };
        for y in 0..MACRO_EDGE {
            for z in 0..MACRO_EDGE {
                for x in 0..MACRO_EDGE {
                    let cell = [x as i32, y as i32, z as i32];
                    if grid.emits(cell, FaceDir::PosY).is_none() {
                        continue;
                    }
                    for (side, &face) in SIDE_FACES.iter().enumerate() {
                        let depth = i32::from(seam_sides[side]);
                        if depth == 0 {
                            continue;
                        }
                        let normal = face.normal();
                        let (nx, ny, nz) = (
                            cell[0] + i32::from(normal[0]),
                            cell[1] + i32::from(normal[1]),
                            cell[2] + i32::from(normal[2]),
                        );
                        if !(0..MACRO_EDGE as i32).contains(&nx)
                            || !(0..MACRO_EDGE as i32).contains(&nz)
                        {
                            continue;
                        }
                        if !masked(nx as usize, ny as usize, nz as usize) {
                            continue;
                        }
                        let top = y as i32 + 1;
                        let bottom = (top - depth).max(0);
                        let plane = match face {
                            FaceDir::NegX => x as u8,
                            FaceDir::PosX => (x + 1) as u8,
                            FaceDir::NegZ => z as u8,
                            FaceDir::PosZ => (z + 1) as u8,
                            FaceDir::NegY | FaceDir::PosY => continue,
                        };
                        let u = if matches!(face, FaceDir::NegX | FaceDir::PosX) {
                            z as u8
                        } else {
                            x as u8
                        };
                        let (material, layer) = source_material(grid, cell, face);
                        for yy in bottom..top {
                            let index = MacroGrid::index(x, yy as usize, z);
                            set_suppressed(&mut suppress, side, index);
                        }
                        curtains.push(curtain_quad(
                            face,
                            plane,
                            u,
                            bottom as u8,
                            top as u8,
                            material,
                            layer,
                        )?);
                    }
                }
            }
        }
    }
    Ok(StitchPlan { suppress, curtains })
}

fn curtain_quad(
    face: FaceDir,
    plane: u8,
    u: u8,
    bottom: u8,
    top: u8,
    material: MaterialId,
    layer: RenderLayer,
) -> Result<Quad, MeshError> {
    let (normal_axis, u_axis, v_axis) = face.axes();
    let mut origin = [0_u8; 3];
    origin[normal_axis] = plane;
    origin[u_axis] = u;
    origin[v_axis] = bottom;
    let extent_v = top.saturating_sub(bottom);
    if extent_v == 0 {
        return Err(MeshError::Invariant);
    }
    Ok(Quad {
        origin,
        extent_u: NonZeroU8::MIN,
        extent_v: NonZeroU8::new(extent_v).ok_or(MeshError::Invariant)?,
        face,
        material,
        layer,
        ao: [3; 4],
        diagonal: QuadDiagonal::Uv,
    })
}

fn merge_macro_mask(
    mask: &mut MacroFaceMask,
    face: FaceDir,
    slice: u8,
    output: &mut Vec<Quad>,
) -> Result<(), MeshError> {
    let (normal_axis, u_axis, v_axis) = face.axes();
    let mut active = [0_u32; MACRO_EDGE];
    for (v, row_bits) in active.iter_mut().enumerate() {
        let mut bits = 0_u32;
        let row_base = v * MACRO_EDGE;
        for (u, cell) in mask[row_base..row_base + MACRO_EDGE].iter().enumerate() {
            if cell.is_some() {
                bits |= 1_u32 << u;
            }
        }
        *row_bits = bits;
    }
    for v in 0..MACRO_EDGE {
        while active[v] != 0 {
            let u = active[v].trailing_zeros() as usize;
            let row_base = v * MACRO_EDGE;
            let Some(key) = mask[row_base + u] else {
                active[v] &= !(1_u32 << u);
                continue;
            };
            let mut width = 1_usize;
            while u + width < MACRO_EDGE
                && (active[v] & (1_u32 << (u + width))) != 0
                && mask[row_base + u + width] == Some(key)
            {
                width += 1;
            }
            let span_mask = if width == MACRO_EDGE {
                u32::MAX
            } else {
                ((1_u32 << width) - 1) << u
            };
            let mut height = 1_usize;
            'find_height: while v + height < MACRO_EDGE {
                if (active[v + height] & span_mask) != span_mask {
                    break;
                }
                let row = (v + height) * MACRO_EDGE + u;
                for col in 0..width {
                    if mask[row + col] != Some(key) {
                        break 'find_height;
                    }
                }
                height += 1;
            }
            for row in 0..height {
                active[v + row] &= !span_mask;
                let start = (v + row) * MACRO_EDGE + u;
                mask[start..start + width].fill(None);
            }
            let mut origin = [0_u8; 3];
            origin[normal_axis] = slice + u8::from(face.positive());
            origin[u_axis] = u8::try_from(u).map_err(|_| MeshError::Invariant)?;
            origin[v_axis] = u8::try_from(v).map_err(|_| MeshError::Invariant)?;
            if output.len() == MAX_DIRECTED_FACES {
                return Err(MeshError::OutputLimit);
            }
            output.push(Quad {
                origin,
                extent_u: NonZeroU8::new(u8::try_from(width).map_err(|_| MeshError::Invariant)?)
                    .ok_or(MeshError::Invariant)?,
                extent_v: NonZeroU8::new(u8::try_from(height).map_err(|_| MeshError::Invariant)?)
                    .ok_or(MeshError::Invariant)?,
                face,
                material: key.0,
                layer: key.1,
                ao: key.2,
                diagonal: quad_diagonal_for_ao(key.2),
            });
        }
    }
    Ok(())
}

/// Emits vertical skirts on the four horizontal outer boundaries.
fn push_skirt_quads(
    grid: &MacroGrid<'_, '_>,
    skirt_depth: u8,
    seam_sides: [u8; 4],
    output: &mut Vec<Quad>,
) -> Result<(), MeshError> {
    if skirt_depth == 0 && seam_sides == [0; 4] {
        return Ok(());
    }
    let depth = i32::from(skirt_depth);
    for (side, &face) in SIDE_FACES.iter().enumerate() {
        // Stitched sides already emitted full boundary curtains (including culled cases).
        if seam_sides[side] != 0 || skirt_depth == 0 {
            continue;
        }
        let (normal_axis, u_axis, v_axis) = face.axes();
        let boundary = i32::from(face.positive()) * (MACRO_EDGE as i32 - 1);
        let plane = u8::from(face.positive()) * MACRO_EDGE as u8;
        for u in 0..MACRO_EDGE as i32 {
            for y in 0..MACRO_EDGE as i32 {
                let mut cell = [0_i32; 3];
                cell[normal_axis] = boundary;
                cell[u_axis] = u;
                cell[v_axis] = y;
                // A visible (non-culled) side face already closes the seam: no skirt.
                if grid.emits(cell, face).is_some() {
                    continue;
                }
                // Only an exposed top edge needs a hanging curtain.
                if grid.emits(cell, FaceDir::PosY).is_none() {
                    continue;
                }
                let (material, layer) = source_material(grid, cell, face);
                let mut curtain = 1_i32;
                while curtain < depth && y - curtain >= 0 {
                    let mut below = cell;
                    below[v_axis] = y - curtain;
                    let below_block = grid.block(below[0], below[1], below[2]);
                    if render_layer(grid.input.registry, below_block).is_none()
                        || grid.emits(below, face).is_some()
                    {
                        break;
                    }
                    curtain += 1;
                }
                let top = y + 1;
                let bottom = (top - curtain).max(0);
                let extent_v = u8::try_from(top - bottom).map_err(|_| MeshError::Invariant)?;
                if extent_v == 0 {
                    continue;
                }
                let mut origin = [0_u8; 3];
                origin[normal_axis] = plane;
                origin[u_axis] = u8::try_from(u).map_err(|_| MeshError::Invariant)?;
                origin[v_axis] = u8::try_from(bottom).map_err(|_| MeshError::Invariant)?;
                if output.len() == MAX_DIRECTED_FACES {
                    return Err(MeshError::OutputLimit);
                }
                output.push(Quad {
                    origin,
                    extent_u: NonZeroU8::MIN,
                    extent_v: NonZeroU8::new(extent_v).ok_or(MeshError::Invariant)?,
                    face,
                    material,
                    layer,
                    ao: [3; 4],
                    diagonal: QuadDiagonal::Uv,
                });
            }
        }
    }
    Ok(())
}

fn render_layer(registry: &BlockRegistry, block: BlockStateId) -> Option<RenderLayer> {
    match registry.get(block)?.render {
        RenderKind::Invisible => None,
        RenderKind::Opaque => Some(RenderLayer::Opaque),
        RenderKind::Cutout => Some(RenderLayer::Cutout),
        RenderKind::Translucent => Some(RenderLayer::Translucent),
    }
}

/// Material and render layer of a boundary cell's outward side face.
fn source_material(
    grid: &MacroGrid<'_, '_>,
    cell: [i32; 3],
    face: FaceDir,
) -> (MaterialId, RenderLayer) {
    let source = grid.block(cell[0], cell[1], cell[2]);
    let Some(def) = grid.input.registry.get(source) else {
        return (MaterialId(0), RenderLayer::Opaque);
    };
    let layer = match def.render {
        RenderKind::Invisible => RenderLayer::Opaque,
        RenderKind::Opaque => RenderLayer::Opaque,
        RenderKind::Cutout => RenderLayer::Cutout,
        RenderKind::Translucent => RenderLayer::Translucent,
    };
    (def.face_materials[face.material_index()], layer)
}

#[cfg(test)]
mod tests {
    use voxy_world::{
        BlockDef, CollisionShape, InterfaceGroupId, Occlusion, RenderKind, ResourceKey,
    };

    use super::*;
    use crate::neighborhood::HALO_OFFSETS;
    use crate::types::LocalAabb;

    struct Fixture {
        registry: BlockRegistry,
        air: BlockStateId,
        stone: BlockStateId,
        glass: BlockStateId,
        water: BlockStateId,
    }

    fn block(
        name: &str,
        render: RenderKind,
        occlusion: Occlusion,
        group: Option<u16>,
        material: u16,
    ) -> BlockDef {
        BlockDef {
            key: ResourceKey::parse(format!("voxy:{name}")).unwrap(),
            render,
            occlusion,
            collision: if occlusion == Occlusion::FullCube {
                CollisionShape::FullCube
            } else {
                CollisionShape::Empty
            },
            face_materials: [MaterialId(material); 6],
            translucent_interface_group: group.map(InterfaceGroupId),
            emission: 0,
            blast_resistance: if render == RenderKind::Invisible {
                0
            } else {
                20
            },
        }
    }

    fn fixture() -> Fixture {
        let registry = BlockRegistry::new(vec![
            block("air", RenderKind::Invisible, Occlusion::None, None, 0),
            block("stone", RenderKind::Opaque, Occlusion::FullCube, None, 1),
            block(
                "glass",
                RenderKind::Translucent,
                Occlusion::None,
                Some(1),
                2,
            ),
            block(
                "water",
                RenderKind::Translucent,
                Occlusion::None,
                Some(2),
                3,
            ),
        ])
        .unwrap();
        let id = |name: &str| {
            registry
                .find(&ResourceKey::parse(format!("voxy:{name}")).unwrap())
                .unwrap()
        };
        Fixture {
            air: id("air"),
            stone: id("stone"),
            glass: id("glass"),
            water: id("water"),
            registry,
        }
    }

    fn empty_cells() -> MacroCells {
        voxy_world::empty_macro_cells()
    }

    fn fill_cells(block: BlockStateId) -> MacroCells {
        let mut cells = voxy_world::empty_macro_cells();
        cells.fill(block);
        cells
    }

    fn idx(x: usize, y: usize, z: usize) -> usize {
        x + 32 * (z + 32 * y)
    }

    fn neighbors_for(positive_x: Option<&MacroCells>) -> [Option<&MacroCells>; 26] {
        let mut neighbors = [None; 26];
        for (index, offset) in HALO_OFFSETS.into_iter().enumerate() {
            if offset.dx == 1 && offset.dy == 0 && offset.dz == 0 {
                neighbors[index] = positive_x;
            }
        }
        neighbors
    }

    fn all_side_neighbors<'a>(
        center: &'a MacroCells,
        sides: &'a [MacroCells; 4],
    ) -> [Option<&'a MacroCells>; 26] {
        let mut neighbors = [None; 26];
        for (index, offset) in HALO_OFFSETS.into_iter().enumerate() {
            let side = match (offset.dx, offset.dy, offset.dz) {
                (-1, 0, 0) => Some(&sides[0]),
                (1, 0, 0) => Some(&sides[1]),
                (0, 0, -1) => Some(&sides[2]),
                (0, 0, 1) => Some(&sides[3]),
                _ => None,
            };
            neighbors[index] =
                side.or(((offset.dx, offset.dy, offset.dz) == (0, 0, 0)).then_some(center));
        }
        neighbors
    }

    fn build(
        fixture: &Fixture,
        center: &MacroCells,
        neighbors: [Option<&MacroCells>; 26],
        skirt_depth: u8,
    ) -> ChunkMesh {
        let input = MacroMeshingInput {
            center,
            neighbors,
            registry: &fixture.registry,
            skirt_depth,
            seam_sides: [0; 4],
            cutout: None,
        };
        build_macro_mesh(&input, &CancelToken::new()).unwrap()
    }

    fn face_quads(mesh: &ChunkMesh, face: FaceDir) -> Vec<&Quad> {
        mesh.opaque
            .iter()
            .chain(&mesh.cutout)
            .chain(&mesh.translucent)
            .filter(|quad| quad.face == face)
            .collect()
    }

    #[test]
    fn empty_macro_volume_yields_empty_mesh() {
        let fixture = fixture();
        let center = empty_cells();
        let mesh = build(&fixture, &center, [None; 26], MACRO_SKIRT_DEPTH);
        assert_eq!(mesh.quad_count(), 0);
        assert_eq!(mesh.bounds, LocalAabb::EMPTY);
        assert_eq!(mesh.to_packed_64().quad_count(), 0);
    }

    #[test]
    fn single_interior_cell_has_six_faces_without_skirts() {
        let fixture = fixture();
        let mut center = empty_cells();
        center[idx(5, 6, 7)] = fixture.stone;
        let mesh = build(&fixture, &center, [None; 26], MACRO_SKIRT_DEPTH);
        assert_eq!(mesh.quad_count(), 6);
        assert_eq!(
            mesh.bounds,
            LocalAabb {
                min: [5, 6, 7],
                max: [6, 7, 8]
            }
        );
        for face in FaceDir::ALL {
            assert_eq!(face_quads(&mesh, face).len(), 1, "{face:?}");
        }
    }

    #[test]
    fn interior_faces_cull_and_neighbors_cull_shared_boundaries() {
        let fixture = fixture();
        let center = fill_cells(fixture.stone);
        let isolated = build(&fixture, &center, [None; 26], MACRO_SKIRT_DEPTH);
        // Full solid chunk: interior faces culled, only the six outer walls remain.
        assert_eq!(isolated.quad_count(), 6);
        let mut all_solid: [Option<&MacroCells>; 26] = [None; 26];
        let solid = fill_cells(fixture.stone);
        for (index, offset) in HALO_OFFSETS.into_iter().enumerate() {
            if !(offset.dx == 0 && offset.dy == 0 && offset.dz == 0) {
                all_solid[index] = Some(&solid);
            }
        }
        let inside = build(&fixture, &center, all_solid, MACRO_SKIRT_DEPTH);
        assert_eq!(inside.quad_count(), 0);
    }

    #[test]
    fn skirts_appear_on_all_four_outer_edges_when_neighbors_continue() {
        let fixture = fixture();
        let center = fill_cells(fixture.stone);
        let sides = [
            fill_cells(fixture.stone),
            fill_cells(fixture.stone),
            fill_cells(fixture.stone),
            fill_cells(fixture.stone),
        ];
        let neighbors = all_side_neighbors(&center, &sides);
        let mesh = build(&fixture, &center, neighbors, 2);
        // Top and bottom are the only non-culled regular faces; the four side walls are
        // culled by solid neighbors, so each side contributes 32 hanging skirt quads
        // covering two coarse cells below the top surface.
        assert_eq!(face_quads(&mesh, FaceDir::PosY).len(), 1);
        assert_eq!(face_quads(&mesh, FaceDir::NegY).len(), 1);
        for (face, axis) in [
            (FaceDir::NegX, 0),
            (FaceDir::PosX, 0),
            (FaceDir::NegZ, 2),
            (FaceDir::PosZ, 2),
        ] {
            let plane = if face.positive() { 32 } else { 0 };
            let skirts = face_quads(&mesh, face);
            assert_eq!(skirts.len(), 32, "{face:?} skirts");
            assert!(
                skirts.iter().all(|quad| quad.origin[axis] == plane
                    && quad.origin[1] == 30
                    && quad.extent_v.get() == 2),
                "{face:?} skirt geometry"
            );
        }
        assert_eq!(mesh.quad_count(), 2 + 4 * 32);
    }

    #[test]
    fn skirt_curtain_hangs_below_exposed_top_and_avoids_duplicates() {
        let fixture = fixture();
        let mut center = empty_cells();
        for y in 0..3 {
            center[idx(31, y, 0)] = fixture.stone;
        }
        assert_eq!(
            center[idx(31, 3, 0)],
            fixture.air,
            "top of column is exposed"
        );
        let mut neighbor = empty_cells();
        for y in 0..3 {
            neighbor[idx(0, y, 0)] = fixture.stone;
        }
        let mesh = build(
            &fixture,
            &center,
            neighbors_for(Some(&neighbor)),
            MACRO_SKIRT_DEPTH,
        );
        let pos_x = face_quads(&mesh, FaceDir::PosX);
        assert_eq!(
            pos_x.len(),
            1,
            "one merged skirt, no duplicate regular face"
        );
        let skirt = pos_x[0];
        assert_eq!(skirt.origin, [32, 1, 0]);
        assert_eq!(skirt.extent_u.get(), 1);
        assert_eq!(skirt.extent_v.get(), 2);
        assert_eq!(skirt.material, MaterialId(1));

        // Without the neighbor across the boundary the regular side faces are emitted
        // instead, and no skirt duplicates them.
        let open = build(&fixture, &center, [None; 26], MACRO_SKIRT_DEPTH);
        let open_pos_x = face_quads(&open, FaceDir::PosX);
        assert_eq!(open_pos_x.len(), 1);
        assert_eq!(open_pos_x[0].origin, [32, 0, 0]);
        assert_eq!(open_pos_x[0].extent_v.get(), 3);

        // A shorter neighbor leaves the exposed upper drop to regular faces; the lower
        // cells are culled and skirted only where the neighbor is solid.
        let mut shorter = empty_cells();
        for y in 0..2 {
            shorter[idx(0, y, 0)] = fixture.stone;
        }
        let stepped = build(
            &fixture,
            &center,
            neighbors_for(Some(&shorter)),
            MACRO_SKIRT_DEPTH,
        );
        let stepped_pos_x = face_quads(&stepped, FaceDir::PosX);
        assert_eq!(stepped_pos_x.len(), 1);
        assert_eq!(stepped_pos_x[0].origin, [32, 2, 0]);
        assert_eq!(stepped_pos_x[0].extent_v.get(), 1);
    }

    #[test]
    fn neighbor_seam_is_watertight_between_unequal_heights() {
        let fixture = fixture();
        // Tall column at the +X boundary of the center chunk (top at coarse y = 5).
        let mut center = empty_cells();
        for y in 0..5 {
            center[idx(31, y, 0)] = fixture.stone;
        }
        // Shorter column at the -X boundary of the +X neighbor (top at coarse y = 2).
        let mut neighbor = empty_cells();
        for y in 0..2 {
            neighbor[idx(0, y, 0)] = fixture.stone;
        }
        let mut center_neighbors = [None; 26];
        let mut neighbor_neighbors = [None; 26];
        for (index, offset) in HALO_OFFSETS.into_iter().enumerate() {
            if (offset.dx, offset.dy, offset.dz) == (1, 0, 0) {
                center_neighbors[index] = Some(&neighbor);
            }
            if (offset.dx, offset.dy, offset.dz) == (-1, 0, 0) {
                neighbor_neighbors[index] = Some(&center);
            }
        }
        let tall = build(&fixture, &center, center_neighbors, MACRO_SKIRT_DEPTH);
        let short = build(&fixture, &neighbor, neighbor_neighbors, MACRO_SKIRT_DEPTH);
        // Collect every vertical quad on the shared plane: tall regular faces sit on
        // x = 32, short skirts sit on x = 0 (the same world plane).
        let mut intervals: Vec<(u8, u8)> = face_quads(&tall, FaceDir::PosX)
            .into_iter()
            .filter(|quad| quad.origin[0] == 32)
            .map(|quad| (quad.origin[1], quad.origin[1] + quad.extent_v.get()))
            .collect();
        intervals.extend(
            face_quads(&short, FaceDir::NegX)
                .into_iter()
                .filter(|quad| quad.origin[0] == 0)
                .map(|quad| (quad.origin[1], quad.origin[1] + quad.extent_v.get())),
        );
        intervals.sort_unstable();
        let mut covered = 0_u8;
        for (start, end) in intervals {
            assert!(
                start <= covered,
                "gap below coarse y={start}, covered={covered}"
            );
            covered = covered.max(end);
        }
        assert_eq!(
            covered, 5,
            "boundary curtain covers the full height difference"
        );
    }

    #[test]
    fn translucent_layers_and_interface_groups_survive_macro_meshing() {
        let fixture = fixture();
        let mut center = empty_cells();
        center[idx(4, 5, 6)] = fixture.glass;
        let mesh = build(&fixture, &center, [None; 26], MACRO_SKIRT_DEPTH);
        assert_eq!(mesh.opaque.len(), 0);
        assert_eq!(mesh.cutout.len(), 0);
        assert_eq!(mesh.translucent.len(), 6);
        assert!(mesh.translucent.iter().all(|q| q.material == MaterialId(2)));
        // A neighboring macro chunk continuing the same glass group culls the shared
        // face and emits a hanging translucent skirt at the exposed top edge.
        let glass = fill_cells(fixture.glass);
        let mesh = build(
            &fixture,
            &glass,
            neighbors_for(Some(&glass)),
            MACRO_SKIRT_DEPTH,
        );
        assert_eq!(mesh.opaque.len(), 0);
        assert!(!mesh.translucent.is_empty());
        assert!(
            mesh.translucent
                .iter()
                .all(|q| q.layer == RenderLayer::Translucent)
        );
        // Different translucent groups still emit faces between them.
        let mut water_neighbor = empty_cells();
        water_neighbor[idx(0, 0, 0)] = fixture.water;
        let mut glass_center = empty_cells();
        glass_center[idx(31, 0, 0)] = fixture.glass;
        let mesh = build(
            &fixture,
            &glass_center,
            neighbors_for(Some(&water_neighbor)),
            MACRO_SKIRT_DEPTH,
        );
        assert_eq!(face_quads(&mesh, FaceDir::PosX).len(), 1);
        assert_eq!(
            face_quads(&mesh, FaceDir::PosX)[0].layer,
            RenderLayer::Translucent
        );
    }

    #[test]
    fn macro_mesh_is_deterministic_and_packs_within_64_bit_bounds() {
        let fixture = fixture();
        let mut center = empty_cells();
        for y in 0..32 {
            for z in 0..32 {
                for x in 0..32 {
                    if (x as i32 - 16).pow(2) + (y as i32 - 8).pow(2) + (z as i32 - 12).pow(2) < 120
                    {
                        center[idx(x, y, z)] = fixture.stone;
                    }
                }
            }
        }
        let mut neighbor = empty_cells();
        for y in 0..8 {
            for z in 0..8 {
                for x in 0..8 {
                    neighbor[idx(31 - x, y, 31 - z)] = fixture.stone;
                }
            }
        }
        let neighbors = neighbors_for(Some(&neighbor));
        let first = build(&fixture, &center, neighbors, MACRO_SKIRT_DEPTH);
        let second = build(&fixture, &center, neighbors, MACRO_SKIRT_DEPTH);
        assert_eq!(first, second);
        assert!(first.quad_count() > 6);
        let packed = first.to_packed_64();
        assert_eq!(packed.quad_count(), first.quad_count());
        for quad in first
            .opaque
            .iter()
            .chain(&first.cutout)
            .chain(&first.translucent)
        {
            assert!(quad.origin.iter().all(|&v| v <= 32));
            assert_eq!(quad.pack_64().unpack(), Some(*quad));
        }
        let cancelled = CancelToken::new();
        cancelled.cancel();
        let input = MacroMeshingInput {
            center: &center,
            neighbors,
            registry: &fixture.registry,
            skirt_depth: MACRO_SKIRT_DEPTH,
            seam_sides: [0; 4],
            cutout: None,
        };
        assert_eq!(
            build_macro_mesh(&input, &cancelled),
            Err(MeshError::Cancelled)
        );
    }

    fn build_stitched(
        fixture: &Fixture,
        center: &MacroCells,
        seam_sides: [u8; 4],
        cutout: Option<&MacroCellMask>,
    ) -> ChunkMesh {
        let input = MacroMeshingInput {
            center,
            neighbors: [None; 26],
            registry: &fixture.registry,
            skirt_depth: MACRO_SKIRT_DEPTH,
            seam_sides,
            cutout,
        };
        build_macro_mesh(&input, &CancelToken::new()).unwrap()
    }

    fn vertical_intervals(mesh: &ChunkMesh, face: FaceDir, plane: u8, u: u8) -> Vec<(u8, u8)> {
        let (normal_axis, u_axis, v_axis) = face.axes();
        let mut out = Vec::new();
        for quad in mesh
            .opaque
            .iter()
            .chain(&mesh.cutout)
            .chain(&mesh.translucent)
        {
            if quad.face != face || quad.origin[normal_axis] != plane {
                continue;
            }
            let u0 = quad.origin[u_axis];
            let u1 = u0 + quad.extent_u.get();
            if (u0..u1).contains(&u) {
                let v0 = quad.origin[v_axis];
                out.push((v0, v0 + quad.extent_v.get()));
            }
        }
        out.sort_unstable();
        out
    }

    fn assert_tiling(intervals: &[(u8, u8)], expected_top: u8) {
        let mut covered = 0_u8;
        for &(start, end) in intervals {
            assert_eq!(
                start, covered,
                "curtain/wall intervals must tile without gaps or duplicates"
            );
            covered = end;
        }
        assert_eq!(covered, expected_top, "wall must reach the expected top");
    }

    #[test]
    fn seam_sides_replace_top_boundary_faces_without_duplicates() {
        let fixture = fixture();
        let center = fill_cells(fixture.stone);
        let stitched = build_stitched(&fixture, &center, [2; 4], None);
        for (face, plane) in [
            (FaceDir::NegX, 0),
            (FaceDir::PosX, 32),
            (FaceDir::NegZ, 0),
            (FaceDir::PosZ, 32),
        ] {
            let intervals = vertical_intervals(&stitched, face, plane, 0);
            assert_tiling(&intervals, 32);
            let quads = face_quads(&stitched, face);
            let curtain = quads
                .iter()
                .find(|quad| quad.origin[1] == 30 && quad.extent_v.get() == 2);
            assert!(
                curtain.is_some(),
                "{face:?} must carry a top stitching skirt"
            );
        }
        // Same input without seam sides keeps the unstitched wall as a single merged face.
        let plain = build_stitched(&fixture, &center, [0; 4], None);
        let plain_wall = vertical_intervals(&plain, FaceDir::PosX, 32, 0);
        assert_eq!(plain_wall, vec![(0, 32)]);
        // Stitched build is deterministic.
        assert_eq!(stitched, build_stitched(&fixture, &center, [2; 4], None));
    }

    #[test]
    fn cutout_boundary_emits_stitching_skirt_replacing_top_wall_faces() {
        let fixture = fixture();
        let mut cutout: MacroCellMask = [0; MACRO_MASK_WORDS];
        let mut center = fill_cells(fixture.stone);
        for y in 0..32_usize {
            for z in 0..32_usize {
                for x in 0..16_usize {
                    let index = x + 32 * (z + 32 * y);
                    cutout[index / 64] |= 1_u64 << (index % 64);
                    center[index] = fixture.air;
                }
            }
        }
        let mesh = build_stitched(&fixture, &center, [2; 4], Some(&cutout));
        // Cutout wall sits on coarse plane x = 16, facing the masked near side (-X).
        let cutout_wall = vertical_intervals(&mesh, FaceDir::NegX, 16, 0);
        assert_tiling(&cutout_wall, 32);
        let quads = face_quads(&mesh, FaceDir::NegX);
        let curtain = quads
            .iter()
            .find(|quad| quad.origin[0] == 16 && quad.origin[1] == 30 && quad.extent_v.get() == 2);
        assert!(curtain.is_some(), "cutout boundary must carry a top skirt");
        assert!(
            quads.iter().all(|quad| quad.origin[0] >= 16),
            "no face may sit inside the masked columns"
        );
        // Masked outer boundary x = 0 has no solid cells, so no wall or curtain there.
        assert!(vertical_intervals(&mesh, FaceDir::NegX, 0, 0).is_empty());
        // The opposite outer side is stitched normally.
        assert_tiling(&vertical_intervals(&mesh, FaceDir::PosX, 32, 0), 32);
        // No duplicate same-facing quads anywhere: each (face, plane, u, v) is unique.
        let mut keys = Vec::new();
        for quad in mesh
            .opaque
            .iter()
            .chain(&mesh.cutout)
            .chain(&mesh.translucent)
        {
            let (normal_axis, u_axis, v_axis) = quad.face.axes();
            let key = (
                quad.face,
                quad.origin[normal_axis],
                quad.origin[u_axis],
                quad.origin[v_axis],
                quad.extent_u.get(),
                quad.extent_v.get(),
            );
            assert!(
                keys.iter().all(|existing| *existing != key),
                "duplicate quad"
            );
            keys.push(key);
        }
        // Without seam sides the cutout wall is a plain merged regular wall (old behavior).
        let plain = build_stitched(&fixture, &center, [0; 4], Some(&cutout));
        let plain_quads = face_quads(&plain, FaceDir::NegX);
        assert!(
            plain_quads
                .iter()
                .all(|quad| !(quad.origin[0] == 16 && quad.extent_v.get() == 2))
        );
    }
}
