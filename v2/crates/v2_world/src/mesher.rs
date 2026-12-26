use crate::{BlockId, CHUNK_SIZE, ChunkPos, VoxelWorld};
use v2_math::IVec3;

/// Single voxel vertex packed with PBR parameters and baked vertex AO.
#[derive(Clone, Copy, Debug, Default)]
pub struct VoxelVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    /// `[roughness, metallic, ambient_occlusion]`
    pub pbr_ao: [f32; 3],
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

/// Builds a greedy-meshed `ChunkMesh` with cross-chunk face culling and 4-level baked AO.
pub fn mesh_chunk(world: &VoxelWorld, cpos: ChunkPos) -> Option<ChunkMesh> {
    let chunk = world.chunk(cpos)?;
    if chunk.is_empty() {
        return Some(ChunkMesh {
            pos: cpos,
            epoch: chunk.epoch,
            vertices: Vec::new(),
            indices: Vec::new(),
        });
    }

    let origin = cpos.origin_world();
    let s = CHUNK_SIZE as i32;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut mask = vec![None::<MaskCell>; CHUNK_SIZE * CHUNK_SIZE];

    for face in &FACES {
        let mut p = [0i32; 3];
        for slice in 0..s {
            mask.fill(None);
            p[face.axis] = slice;

            for v_idx in 0..s {
                for u_idx in 0..s {
                    let u_coord = if face.u_sign > 0 {
                        u_idx
                    } else {
                        s - 1 - u_idx
                    };
                    let v_coord = if face.v_sign > 0 {
                        v_idx
                    } else {
                        s - 1 - v_idx
                    };
                    p[face.u_axis] = u_coord;
                    p[face.v_axis] = v_coord;

                    let world_p = IVec3::new(origin.x + p[0], origin.y + p[1], origin.z + p[2]);
                    let id = chunk.get(p[0] as usize, p[1] as usize, p[2] as usize);
                    if id == BlockId::AIR || !world.blocks.is_opaque(id) {
                        continue;
                    }
                    let n_off = IVec3::new(face.normal[0], face.normal[1], face.normal[2]);
                    let adj_p = world_p + n_off;
                    if world.is_opaque(adj_p) {
                        continue;
                    }

                    // Compute 4 corner AO levels on the neighbor plane.
                    let mut ao = [3u8; 4];
                    let corners = [(-1i32, -1i32), (1, -1), (1, 1), (-1, 1)];
                    for (ci, (du, dv)) in corners.iter().enumerate() {
                        let mut s1 = [0i32; 3];
                        let mut s2 = [0i32; 3];
                        let mut cn = [0i32; 3];
                        s1[face.u_axis] = du * face.u_sign;
                        s2[face.v_axis] = dv * face.v_sign;
                        cn[face.u_axis] = du * face.u_sign;
                        cn[face.v_axis] = dv * face.v_sign;
                        let o1 = world.is_opaque(adj_p + IVec3::new(s1[0], s1[1], s1[2]));
                        let o2 = world.is_opaque(adj_p + IVec3::new(s2[0], s2[1], s2[2]));
                        let oc = world.is_opaque(adj_p + IVec3::new(cn[0], cn[1], cn[2]));
                        ao[ci] = vertex_ao(o1, o2, oc);
                    }

                    mask[u_idx as usize + v_idx as usize * CHUNK_SIZE] =
                        Some(MaskCell { block: id, ao });
                }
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
                        &mut vertices,
                        &mut indices,
                        world,
                        face,
                        slice,
                        u0 as i32,
                        v0 as i32,
                        w as i32,
                        h as i32,
                        cell,
                    );
                    u0 += w;
                }
            }
        }
    }

    Some(ChunkMesh {
        pos: cpos,
        epoch: chunk.epoch,
        vertices,
        indices,
    })
}

#[allow(clippy::too_many_arguments)]
fn emit_quad(
    vertices: &mut Vec<VoxelVertex>,
    indices: &mut Vec<u32>,
    world: &VoxelWorld,
    face: &FaceSpec,
    slice: i32,
    u0: i32,
    v0: i32,
    w: i32,
    h: i32,
    cell: MaskCell,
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

    let uf0 = u0 as f32;
    let uf1 = (u0 + w) as f32;
    let vf0 = v0 as f32;
    let vf1 = (v0 + h) as f32;

    let def = world.blocks.get(cell.block);
    let color = if face.normal[1] == 1 {
        def.top_albedo.unwrap_or(def.albedo)
    } else {
        def.albedo
    };
    let n = [
        face.normal[0] as f32,
        face.normal[1] as f32,
        face.normal[2] as f32,
    ];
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
            pbr_ao: [def.roughness, def.metallic, AO_CURVE[ao_level as usize]],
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
