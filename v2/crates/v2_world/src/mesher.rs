use crate::light::DAYLIGHT;
use crate::world::Columns;
use crate::{BlockId, BlockRegistry, CHUNK_SIZE, Chunk, ChunkPos, VoxelWorld};

/// Single voxel vertex packed with PBR parameters and baked vertex AO.
#[derive(Clone, Copy, Debug, Default)]
pub struct VoxelVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    /// `[roughness, metallic, ambient_occlusion, light]`, the last one 16 times that of the sky
    /// and that of blocks, both 0 to 15.
    pub pbr_ao: [f32; 4],
    pub emissive: [f32; 3],
}

/// Greedy-meshed geometry for a single 16x16x16 chunk in chunk-local coordinates.
#[derive(Clone, Debug, Default)]
pub struct ChunkMesh {
    pub pos: ChunkPos,
    pub epoch: u64,
    pub vertices: Vec<VoxelVertex>,
    pub indices: Vec<u32>,
}

impl ChunkMesh {
    pub fn quad_count(&self) -> usize {
        self.indices.len() / 6
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct MaskCell {
    block: BlockId,
    ao: [u8; 4],
    /// Of the cell in front of the face.
    light: u8,
    /// It only closes the gap to a finer sea.
    is_seam: bool,
}

struct FaceSpec {
    axis: usize,
    sign: i32,
    normal: [i32; 3],
    u_axis: usize,
    u_sign: i32,
    v_axis: usize,
    v_sign: i32,
}

// Each face chooses (u, v) so that u x v == normal (CCW front face in right-handed Y-up).
const FACES: [FaceSpec; 6] = [
    // +X: u = -Z, v = +Y
    FaceSpec {
        axis: 0,
        sign: 1,
        normal: [1, 0, 0],
        u_axis: 2,
        u_sign: -1,
        v_axis: 1,
        v_sign: 1,
    },
    // -X: u = +Z, v = +Y
    FaceSpec {
        axis: 0,
        sign: -1,
        normal: [-1, 0, 0],
        u_axis: 2,
        u_sign: 1,
        v_axis: 1,
        v_sign: 1,
    },
    // +Y: u = +X, v = -Z
    FaceSpec {
        axis: 1,
        sign: 1,
        normal: [0, 1, 0],
        u_axis: 0,
        u_sign: 1,
        v_axis: 2,
        v_sign: -1,
    },
    // -Y: u = +X, v = +Z
    FaceSpec {
        axis: 1,
        sign: -1,
        normal: [0, -1, 0],
        u_axis: 0,
        u_sign: 1,
        v_axis: 2,
        v_sign: 1,
    },
    // +Z: u = +X, v = +Y
    FaceSpec {
        axis: 2,
        sign: 1,
        normal: [0, 0, 1],
        u_axis: 0,
        u_sign: 1,
        v_axis: 1,
        v_sign: 1,
    },
    // -Z: u = -X, v = +Y
    FaceSpec {
        axis: 2,
        sign: -1,
        normal: [0, 0, -1],
        u_axis: 0,
        u_sign: -1,
        v_axis: 1,
        v_sign: 1,
    },
];

const AO_CURVE: [f32; 4] = [0.32, 0.56, 0.78, 1.0];

fn vertex_ao(side1: bool, side2: bool, corner: bool) -> u8 {
    if side1 && side2 {
        0
    } else {
        3 - (side1 as u8 + side2 as u8 + corner as u8)
    }
}

/// Part of a block by which the faces of terrain reach over each other. Where the corner of one lies
/// on the edge of another, rounding would leave pixels uncovered.
pub(crate) const OVERLAP: f32 = 0.002;

const EDGE: usize = CHUNK_SIZE + 2;

/// Stands for a column that something else shows.
const CUT: BlockId = BlockId(u16::MAX);

/// The blocks of a chunk and one more at every side.
pub(crate) struct Halo {
    blocks: [BlockId; EDGE * EDGE * EDGE],
    light: [u8; EDGE * EDGE * EDGE],
}

fn halo_index([x, y, z]: [i32; 3]) -> usize {
    ((x + 1) + EDGE as i32 * ((z + 1) + EDGE as i32 * (y + 1))) as usize
}

impl Halo {
    pub(crate) fn new<'a>(pos: ChunkPos, chunk: impl Fn(ChunkPos) -> Option<&'a Chunk>) -> Self {
        let mut halo = Self {
            blocks: [BlockId::AIR; EDGE * EDGE * EDGE],
            light: [DAYLIGHT; EDGE * EDGE * EDGE],
        };
        let s = CHUNK_SIZE as i32;
        // Cells of the chunk beside this one that are needed, and where they go.
        let side = |d: i32| match d {
            -1 => (s - 1..s, -s),
            0 => (0..s, 0),
            _ => (0..1, s),
        };
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let Some(near) = chunk(ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz))
                    else {
                        continue;
                    };
                    let ((xs, x_to), (ys, y_to), (zs, z_to)) = (side(dx), side(dy), side(dz));
                    for y in ys {
                        for z in zs.clone() {
                            let count = xs.len();
                            let from = Chunk::idx(xs.start as usize, y as usize, z as usize);
                            let to = halo_index([xs.start + x_to, y + y_to, z + z_to]);
                            halo.blocks[to..to + count]
                                .copy_from_slice(&near.blocks()[from..from + count]);
                            if let Some(light) = &near.light {
                                halo.light[to..to + count]
                                    .copy_from_slice(&light[from..from + count]);
                            }
                        }
                    }
                }
            }
        }
        halo
    }

    /// Takes columns away, by bits in rows along x.
    pub(crate) fn cut(&mut self, rows: &Columns) {
        for (i, block) in self.blocks.iter_mut().enumerate() {
            if rows[i / EDGE % EDGE] >> (i % EDGE) & 1 == 1 {
                *block = CUT;
            }
        }
    }

    /// Greedy-meshed faces of the middle with 4-level baked AO.
    pub(crate) fn mesh(&self, registry: &BlockRegistry, overlap: f32) -> ChunkMesh {
        let s = CHUNK_SIZE as i32;
        let mut mesh = ChunkMesh::default();
        let mut mask = vec![None::<MaskCell>; CHUNK_SIZE * CHUNK_SIZE];
        let opaque: Vec<bool> = registry.ids().map(|id| registry.is_opaque(id)).collect();
        let is_opaque = |i: usize| opaque.get(self.blocks[i].0 as usize) == Some(&true);
        // Steps along x, y and z.
        let strides = [1, (EDGE * EDGE) as i32, EDGE as i32];

        for face in &FACES {
            let mut p = [0i32; 3];
            let front = strides[face.axis] * face.sign;
            let u_stride = strides[face.u_axis] * face.u_sign;
            let v_stride = strides[face.v_axis] * face.v_sign;
            for slice in 0..s {
                mask.fill(None);
                p[face.axis] = slice;
                let mut is_bare = true;

                for v_idx in 0..s {
                    for u_idx in 0..s {
                        p[face.u_axis] = if face.u_sign > 0 {
                            u_idx
                        } else {
                            s - 1 - u_idx
                        };
                        p[face.v_axis] = if face.v_sign > 0 {
                            v_idx
                        } else {
                            s - 1 - v_idx
                        };
                        let at = halo_index(p);
                        let ahead = at as i32 + front;
                        if !is_opaque(at) || is_opaque(ahead as usize) {
                            continue;
                        }
                        is_bare = false;
                        let is_seam =
                            self.blocks[ahead as usize] == CUT && self.blocks[at] == BlockId::WATER;

                        // Compute 4 corner AO levels on the neighbor plane.
                        let ao = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(du, dv)| {
                            let (u, v) = (du * u_stride, dv * v_stride);
                            let is_filled = |by: i32| is_opaque((ahead + by) as usize);
                            vertex_ao(is_filled(u), is_filled(v), is_filled(u + v))
                        });
                        mask[u_idx as usize + v_idx as usize * CHUNK_SIZE] = Some(MaskCell {
                            block: self.blocks[at],
                            ao,
                            light: self.light[ahead as usize],
                            is_seam,
                        });
                    }
                }
                if is_bare {
                    continue;
                }

                // Greedy 2D rectangle merging across `(u_idx, v_idx)`.
                for v0 in 0..CHUNK_SIZE {
                    let mut u0 = 0;
                    while u0 < CHUNK_SIZE {
                        let Some(cell) = mask[u0 + v0 * CHUNK_SIZE] else {
                            u0 += 1;
                            continue;
                        };
                        let mut w = 1;
                        while u0 + w < CHUNK_SIZE && mask[u0 + w + v0 * CHUNK_SIZE] == Some(cell) {
                            w += 1;
                        }
                        let mut h = 1;
                        'grow: while v0 + h < CHUNK_SIZE {
                            for k in 0..w {
                                if mask[u0 + k + (v0 + h) * CHUNK_SIZE] != Some(cell) {
                                    break 'grow;
                                }
                            }
                            h += 1;
                        }
                        for dv in 0..h {
                            for du in 0..w {
                                mask[u0 + du + (v0 + dv) * CHUNK_SIZE] = None;
                            }
                        }

                        emit_quad(
                            &mut mesh.vertices,
                            &mut mesh.indices,
                            registry,
                            face,
                            slice,
                            u0 as i32,
                            v0 as i32,
                            w as i32,
                            h as i32,
                            cell,
                            overlap,
                        );
                        u0 += w;
                    }
                }
            }
        }

        mesh
    }
}

/// Builds a greedy-meshed `ChunkMesh` with cross-chunk face culling and 4-level baked AO.
pub fn mesh_chunk(world: &VoxelWorld, cpos: ChunkPos) -> Option<ChunkMesh> {
    let chunk = world.chunk(cpos)?;
    let mut mesh = match chunk.is_empty() {
        true => ChunkMesh::default(),
        false => Halo::new(cpos, |pos| world.chunk(pos))
            .mesh(&world.blocks, world.window().map_or(0.0, |_| OVERLAP)),
    };
    (mesh.pos, mesh.epoch) = (cpos, chunk.epoch);
    Some(mesh)
}

#[allow(clippy::too_many_arguments)]
fn emit_quad(
    vertices: &mut Vec<VoxelVertex>,
    indices: &mut Vec<u32>,
    blocks: &BlockRegistry,
    face: &FaceSpec,
    slice: i32,
    u0: i32,
    v0: i32,
    w: i32,
    h: i32,
    cell: MaskCell,
    overlap: f32,
) {
    let s = CHUNK_SIZE as f32;
    let plane = if face.sign > 0 {
        (slice + 1) as f32
    } else {
        slice as f32
    };

    let make_pos = |u_step: f32, v_step: f32| -> [f32; 3] {
        let mut p = [0.0f32; 3];
        p[face.axis] = plane;
        p[face.u_axis] = if face.u_sign > 0 { u_step } else { s - u_step };
        p[face.v_axis] = if face.v_sign > 0 { v_step } else { s - v_step };
        p
    };

    let uf0 = u0 as f32 - overlap;
    let uf1 = (u0 + w) as f32 + overlap;
    let vf0 = v0 as f32 - overlap;
    // Walls do not look out of the ground above them.
    let above = if face.v_axis == 1 { 0.0 } else { overlap };
    let vf1 = (v0 + h) as f32 + above;

    let def = blocks.get(cell.block);
    // The sea is even in all rings, but single pixels of the wall below it come through at a seam.
    // They are not seen when they look like its top.
    let normal = match cell.is_seam {
        true => [0, 1, 0],
        false => face.normal,
    };
    let color = if normal[1] == 1 {
        def.top_albedo.unwrap_or(def.albedo)
    } else {
        def.albedo
    };
    let n = normal.map(|v| v as f32);
    let emissive = def.emissive.to_array();
    let base = vertices.len() as u32;

    let corners = [
        (make_pos(uf0, vf0), cell.ao[0]),
        (make_pos(uf1, vf0), cell.ao[1]),
        (make_pos(uf1, vf1), cell.ao[2]),
        (make_pos(uf0, vf1), cell.ao[3]),
    ];

    for (pos, ao_level) in corners {
        vertices.push(VoxelVertex {
            pos,
            normal: n,
            color: color.to_rgb_array(),
            pbr_ao: [
                def.roughness,
                def.metallic,
                AO_CURVE[ao_level as usize],
                cell.light as f32,
            ],
            emissive,
        });
    }

    // Flip quad diagonal to eliminate ambient-occlusion anisotropy artifacts.
    if cell.ao[0] + cell.ao[2] > cell.ao[1] + cell.ao[3] {
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    } else {
        indices.extend_from_slice(&[base + 1, base + 2, base + 3, base + 1, base + 3, base]);
    }
}
