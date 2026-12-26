use crate::GpuContext;
use std::collections::HashMap;
use std::f32::consts::TAU;
use v2_math::{ByteBuf, Vec3};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
}

pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
}

impl std::fmt::Debug for GpuMesh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuMesh")
            .field("index_count", &self.index_count)
            .finish()
    }
}

const BUILTIN_MESHES: [&str; 5] = ["cube", "sphere", "cylinder", "pyramid", "plane"];

/// Shared pool of built-in procedural meshes plus uploaded mesh assets.
#[derive(Debug)]
pub struct MeshPool {
    meshes: HashMap<String, GpuMesh>,
}

impl MeshPool {
    pub fn with_builtins(gpu: &GpuContext) -> Self {
        let mut pool = Self {
            meshes: HashMap::new(),
        };
        let (v, i) = build_cube();
        pool.upload(gpu, "cube", &v, &i);
        let (v, i) = build_sphere(20, 14);
        pool.upload(gpu, "sphere", &v, &i);
        let (v, i) = build_cylinder(20);
        pool.upload(gpu, "cylinder", &v, &i);
        let (v, i) = build_pyramid();
        pool.upload(gpu, "pyramid", &v, &i);
        let (v, i) = build_plane();
        pool.upload(gpu, "plane", &v, &i);
        pool
    }

    pub fn upload(&mut self, gpu: &GpuContext, name: &str, verts: &[MeshVertex], indices: &[u32]) {
        let mut vb = ByteBuf::with_capacity(verts.len() * 24);
        for v in verts {
            vb.push_f32_array(v.pos);
            vb.push_f32_array(v.normal);
        }
        let mut ib = ByteBuf::with_capacity(indices.len() * 4);
        for &idx in indices {
            ib.push_u32(idx);
        }
        let vertex_buffer = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh_vb"),
                contents: vb.as_bytes(),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let index_buffer = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("mesh_ib"),
                contents: ib.as_bytes(),
                usage: wgpu::BufferUsages::INDEX,
            });
        self.meshes.insert(
            name.to_string(),
            GpuMesh {
                vertex_buffer,
                index_buffer,
                index_count: indices.len() as u32,
            },
        );
    }

    /// Procedural shapes that exist without any asset file.
    pub fn is_builtin(name: &str) -> bool {
        BUILTIN_MESHES.contains(&name)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.meshes.contains_key(name)
    }

    /// Unknown names fall back to the cube so a missing asset stays visible.
    pub fn get(&self, name: &str) -> Option<&GpuMesh> {
        self.meshes.get(name).or_else(|| self.meshes.get("cube"))
    }
}

fn push_quad(verts: &mut Vec<MeshVertex>, indices: &mut Vec<u32>, p: [[f32; 3]; 4], n: [f32; 3]) {
    let base = verts.len() as u32;
    for pos in p {
        verts.push(MeshVertex { pos, normal: n });
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn build_cube() -> (Vec<MeshVertex>, Vec<u32>) {
    let mut v = Vec::with_capacity(24);
    let mut i = Vec::with_capacity(36);
    let h = 0.5;
    push_quad(
        &mut v,
        &mut i,
        [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]],
        [1.0, 0.0, 0.0],
    );
    push_quad(
        &mut v,
        &mut i,
        [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]],
        [-1.0, 0.0, 0.0],
    );
    push_quad(
        &mut v,
        &mut i,
        [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]],
        [0.0, 1.0, 0.0],
    );
    push_quad(
        &mut v,
        &mut i,
        [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]],
        [0.0, -1.0, 0.0],
    );
    push_quad(
        &mut v,
        &mut i,
        [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]],
        [0.0, 0.0, 1.0],
    );
    push_quad(
        &mut v,
        &mut i,
        [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]],
        [0.0, 0.0, -1.0],
    );
    (v, i)
}

fn build_plane() -> (Vec<MeshVertex>, Vec<u32>) {
    let mut v = Vec::new();
    let mut i = Vec::new();
    push_quad(
        &mut v,
        &mut i,
        [
            [-0.5, 0.0, 0.5],
            [0.5, 0.0, 0.5],
            [0.5, 0.0, -0.5],
            [-0.5, 0.0, -0.5],
        ],
        [0.0, 1.0, 0.0],
    );
    (v, i)
}

fn build_sphere(segs: u32, rings: u32) -> (Vec<MeshVertex>, Vec<u32>) {
    let mut v = Vec::new();
    let mut i = Vec::new();
    for r in 0..=rings {
        let theta = (r as f32 / rings as f32) * std::f32::consts::PI;
        let (st, ct) = theta.sin_cos();
        for s in 0..=segs {
            let phi = (s as f32 / segs as f32) * TAU;
            let (sp, cp) = phi.sin_cos();
            let n = [st * cp, ct, st * sp];
            v.push(MeshVertex {
                pos: [n[0] * 0.5, n[1] * 0.5, n[2] * 0.5],
                normal: n,
            });
        }
    }
    let stride = segs + 1;
    for r in 0..rings {
        for s in 0..segs {
            let a = r * stride + s;
            let b = a + stride;
            i.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    (v, i)
}

fn build_cylinder(segs: u32) -> (Vec<MeshVertex>, Vec<u32>) {
    let mut v = Vec::new();
    let mut i = Vec::new();
    for s in 0..segs {
        let a0 = (s as f32 / segs as f32) * TAU;
        let a1 = ((s + 1) as f32 / segs as f32) * TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let p00 = [c0 * 0.5, -0.5, s0 * 0.5];
        let p10 = [c1 * 0.5, -0.5, s1 * 0.5];
        let p11 = [c1 * 0.5, 0.5, s1 * 0.5];
        let p01 = [c0 * 0.5, 0.5, s0 * 0.5];
        let base = v.len() as u32;
        v.push(MeshVertex {
            pos: p00,
            normal: [c0, 0.0, s0],
        });
        v.push(MeshVertex {
            pos: p10,
            normal: [c1, 0.0, s1],
        });
        v.push(MeshVertex {
            pos: p11,
            normal: [c1, 0.0, s1],
        });
        v.push(MeshVertex {
            pos: p01,
            normal: [c0, 0.0, s0],
        });
        i.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);

        // Top cap triangle
        let tc = v.len() as u32;
        v.push(MeshVertex {
            pos: [0.0, 0.5, 0.0],
            normal: [0.0, 1.0, 0.0],
        });
        v.push(MeshVertex {
            pos: p01,
            normal: [0.0, 1.0, 0.0],
        });
        v.push(MeshVertex {
            pos: p11,
            normal: [0.0, 1.0, 0.0],
        });
        i.extend_from_slice(&[tc, tc + 2, tc + 1]);

        // Bottom cap triangle
        let bc = v.len() as u32;
        v.push(MeshVertex {
            pos: [0.0, -0.5, 0.0],
            normal: [0.0, -1.0, 0.0],
        });
        v.push(MeshVertex {
            pos: p10,
            normal: [0.0, -1.0, 0.0],
        });
        v.push(MeshVertex {
            pos: p00,
            normal: [0.0, -1.0, 0.0],
        });
        i.extend_from_slice(&[bc, bc + 2, bc + 1]);
    }
    (v, i)
}

fn build_pyramid() -> (Vec<MeshVertex>, Vec<u32>) {
    // Double-pyramid crystal beacon (octahedron) for a sharp silhouette.
    let mut v = Vec::new();
    let mut i = Vec::new();
    let top = Vec3::new(0.0, 0.65, 0.0);
    let bot = Vec3::new(0.0, -0.65, 0.0);
    let ring = [
        Vec3::new(0.45, 0.0, 0.0),
        Vec3::new(0.0, 0.0, -0.45),
        Vec3::new(-0.45, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 0.45),
    ];
    for s in 0..4 {
        let a = ring[s];
        let b = ring[(s + 1) % 4];
        let n_top = (b - a).cross(top - a).normalize();
        let base = v.len() as u32;
        for p in [a, b, top] {
            v.push(MeshVertex {
                pos: p.to_array(),
                normal: n_top.to_array(),
            });
        }
        i.extend_from_slice(&[base, base + 1, base + 2]);

        let n_bot = (a - b).cross(bot - b).normalize();
        let base2 = v.len() as u32;
        for p in [b, a, bot] {
            v.push(MeshVertex {
                pos: p.to_array(),
                normal: n_bot.to_array(),
            });
        }
        i.extend_from_slice(&[base2, base2 + 1, base2 + 2]);
    }
    (v, i)
}
