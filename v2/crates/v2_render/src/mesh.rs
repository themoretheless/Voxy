use crate::simplify::{Surface, simplify};
use crate::skin_pass::SkinnedVertices;
use crate::{GpuContext, GpuTexture, Outline};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::ops::Range;
use std::sync::Arc;
use v2_assets::{Material, ModelData, ModelPart, split_node};
use v2_math::{Aabb, ByteBuf, Vec3};
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    /// Zero where the triangles are flat.
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// Triangles of one material.
#[derive(Debug)]
pub(crate) struct GpuPart {
    pub indices: Range<u32>,
    /// The same with fewer and fewer triangles.
    pub coarser: Vec<Range<u32>>,
    /// How far `indices` and each of `coarser` may be off, in units of the mesh.
    pub errors: Vec<f32>,
    pub bounds: Aabb,
    pub material: Material,
    pub texture: Option<Arc<GpuTexture>>,
    /// Whether some of its colours let something through.
    pub has_alpha: bool,
}

pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    /// Without those of coarser versions.
    pub index_count: u32,
    pub(crate) parts: Vec<GpuPart>,
    /// For whole models that can move.
    pub(crate) skinned: Option<SkinnedVertices>,
}

impl std::fmt::Debug for GpuMesh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuMesh")
            .field("index_count", &self.index_count)
            .field("parts", &self.parts)
            .finish()
    }
}

/// Bytes of a vertex: position, normal, uv and a colour of four 16-bit shares. With 8 bits dark
/// colours would show steps, because they are linear.
pub(crate) const VERTEX_SIZE: usize = 40;

fn push_vertex(out: &mut ByteBuf, v: &MeshVertex, color: [f32; 4]) {
    out.push_f32_array(v.pos);
    out.push_f32_array(v.normal);
    out.push_f32_array(v.uv);
    let [r, g, b, a] = color.map(|c| (c * 65535.0).round() as u32);
    out.push_u32(r | g << 16);
    out.push_u32(b | a << 16);
}

fn bounds_of(positions: impl Iterator<Item = [f32; 3]>) -> Aabb {
    let points = positions.map(Vec3::from).map(|p| Aabb::new(p, p));
    let all = points.reduce(|a, b| Aabb::new(a.min.min(b.min), a.max.max(b.max)));
    all.unwrap_or_default()
}

impl GpuPart {
    /// Appends coarser versions to the indices of a mesh, whose vertices from `base` on are those
    /// of `surface`.
    fn add_levels(&mut self, surface: &Surface, base: u32, ib: &mut ByteBuf) {
        for level in simplify(surface) {
            let first = (ib.len() / 4) as u32;
            for &index in &level.indices {
                ib.push_u32(base + index);
            }
            self.coarser.push(first..first + level.indices.len() as u32);
            self.errors.push(level.error);
        }
    }
}

impl GpuMesh {
    pub fn new(gpu: &GpuContext, verts: &[MeshVertex], indices: &[u32]) -> Self {
        Self::build(gpu, verts, indices, false)
    }

    fn build(gpu: &GpuContext, verts: &[MeshVertex], indices: &[u32], with_levels: bool) -> Self {
        let mut vb = ByteBuf::with_capacity(verts.len() * VERTEX_SIZE);
        for v in verts {
            push_vertex(&mut vb, v, [1.0; 4]);
        }
        let mut ib = ByteBuf::with_capacity(indices.len() * 4);
        for &idx in indices {
            ib.push_u32(idx);
        }
        let mut part = GpuPart {
            indices: 0..indices.len() as u32,
            coarser: Vec::new(),
            errors: vec![0.0],
            bounds: bounds_of(verts.iter().map(|v| v.pos)),
            material: Material {
                double_sided: false,
                ..Material::default()
            },
            texture: None,
            has_alpha: false,
        };
        if with_levels {
            let positions: Vec<_> = verts.iter().map(|v| v.pos).collect();
            let normals: Vec<_> = verts.iter().map(|v| v.normal).collect();
            let uvs: Vec<_> = verts.iter().map(|v| v.uv).collect();
            let surface = Surface {
                positions: &positions,
                normals: &normals,
                uvs: &uvs,
                colors: &[],
                indices,
            };
            part.add_levels(&surface, 0, &mut ib);
        }
        Self::from_bytes(gpu, &vb, &ib, vec![part])
    }

    /// `textures` are those of the images of `model`.
    fn from_model(
        gpu: &GpuContext,
        model: &ModelData,
        parts: &[ModelPart],
        textures: &[Arc<GpuTexture>],
    ) -> Self {
        let vertices = parts.iter().map(|p| p.mesh.positions.len()).sum::<usize>();
        let mut vb = ByteBuf::with_capacity(vertices * VERTEX_SIZE);
        let (mut ib, mut done, mut bases) = (ByteBuf::new(), Vec::new(), Vec::new());
        for part in parts {
            let mesh = &part.mesh;
            let base = (vb.len() / VERTEX_SIZE) as u32;
            for (i, &pos) in mesh.positions.iter().enumerate() {
                let vertex = MeshVertex {
                    pos,
                    normal: mesh.normals.get(i).copied().unwrap_or_default(),
                    uv: mesh.uvs.get(i).copied().unwrap_or_default(),
                };
                let color = mesh.colors.get(i).copied().unwrap_or([1.0; 4]);
                push_vertex(&mut vb, &vertex, color);
            }
            let first = (ib.len() / 4) as u32;
            for &index in &mesh.indices {
                ib.push_u32(base + index);
            }
            let material = model.materials[part.material].clone();
            done.push(GpuPart {
                indices: first..first + mesh.indices.len() as u32,
                coarser: Vec::new(),
                errors: vec![0.0],
                bounds: bounds_of(mesh.positions.iter().copied()),
                texture: material.image.map(|i| textures[i].clone()),
                material,
                has_alpha: mesh.colors.iter().any(|c| c[3] < 1.0),
            });
            bases.push(base);
        }
        for ((part, done), base) in parts.iter().zip(&mut done).zip(bases) {
            // Holes would change their shape, and bones move vertices apart.
            let has_holes = done.material.cutoff.is_some()
                || done.texture.as_ref().is_some_and(|t| t.has_alpha);
            if has_holes || !model.skins.is_empty() {
                continue;
            }
            let surface = Surface {
                positions: &part.mesh.positions,
                normals: &part.mesh.normals,
                uvs: &part.mesh.uvs,
                colors: &part.mesh.colors,
                indices: &part.mesh.indices,
            };
            done.add_levels(&surface, base, &mut ib);
        }
        Self::from_bytes(gpu, &vb, &ib, done)
    }

    fn from_bytes(gpu: &GpuContext, vb: &ByteBuf, ib: &ByteBuf, parts: Vec<GpuPart>) -> Self {
        let buffer = |label, contents, usage| {
            let label = Some(label);
            let desc = wgpu::util::BufferInitDescriptor {
                label,
                contents,
                usage,
            };
            gpu.device.create_buffer_init(&desc)
        };
        Self {
            vertex_buffer: buffer("mesh_vb", vb.as_bytes(), wgpu::BufferUsages::VERTEX),
            index_buffer: buffer("mesh_ib", ib.as_bytes(), wgpu::BufferUsages::INDEX),
            index_count: parts.iter().map(|p| p.indices.len() as u32).sum(),
            parts,
            skinned: None,
        }
    }
}

const BUILTIN_MESHES: [&str; 6] = ["cube", "sphere", "capsule", "cylinder", "pyramid", "plane"];

/// Geometry of a procedural shape that exists without any asset file.
pub fn builtin_mesh(name: &str) -> Option<(Vec<MeshVertex>, Vec<u32>)> {
    Some(match name {
        "cube" => build_cube(),
        "sphere" => build_sphere(20, 14, 0.0),
        "capsule" => build_sphere(20, 14, 0.5),
        "cylinder" => build_cylinder(20),
        "pyramid" => build_pyramid(),
        "plane" => build_plane(),
        _ => return None,
    })
}

/// Shared pool of built-in procedural meshes plus uploaded models and pictures.
#[derive(Debug)]
pub struct MeshPool {
    meshes: HashMap<String, Arc<GpuMesh>>,
    textures: HashMap<String, Arc<GpuTexture>>,
}

impl MeshPool {
    pub fn with_builtins(gpu: &GpuContext) -> Self {
        let mut pool = Self {
            meshes: HashMap::new(),
            textures: HashMap::new(),
        };
        for name in BUILTIN_MESHES {
            if let Some((v, i)) = builtin_mesh(name) {
                let mesh = GpuMesh::new(gpu, &v, &i);
                pool.meshes.insert(name.to_string(), Arc::new(mesh));
            }
        }
        pool
    }

    /// Large meshes also get coarser versions for when they are far away.
    pub fn upload(&mut self, gpu: &GpuContext, name: &str, verts: &[MeshVertex], indices: &[u32]) {
        let mesh = GpuMesh::build(gpu, verts, indices, true);
        self.meshes.insert(name.to_string(), Arc::new(mesh));
    }

    /// Uploads what `names` mean of a model, the whole file or nodes of it, and tells of each
    /// whether there is such a thing. When the file has changed, nothing it had before is shared.
    pub fn upload_model(
        &mut self,
        gpu: &GpuContext,
        model: &ModelData,
        textures: &[Arc<GpuTexture>],
        names: &[String],
        is_changed: bool,
    ) -> Vec<(String, Result<(), String>)> {
        // Nodes with the same mesh share it, so that they can be drawn at once.
        let mut shared: HashMap<Range<usize>, Arc<GpuMesh>> = HashMap::new();
        if let Some((file, _)) = names.first().map(|n| split_node(n)).filter(|_| !is_changed) {
            for (name, mesh) in &self.meshes {
                let (other, node) = split_node(name);
                if other == file
                    && let Some(node) = node.and_then(|i| model.nodes.get(i))
                {
                    shared.insert(node.parts.clone(), mesh.clone());
                }
            }
        }
        let mut upload = |name: &String| {
            let node = split_node(name).1;
            let parts = model.shown(node)?;
            let build = || {
                let mut mesh = GpuMesh::from_model(gpu, model, &parts, textures);
                if node.is_none() {
                    mesh.skinned = SkinnedVertices::of(gpu, model);
                }
                Arc::new(mesh)
            };
            let mesh = match node.map(|i| model.nodes[i].parts.clone()) {
                Some(range) => shared.entry(range).or_insert_with(build).clone(),
                None => build(),
            };
            self.meshes.insert(name.clone(), mesh);
            Ok(())
        };
        names.iter().map(|n| (n.clone(), upload(n))).collect()
    }

    /// Names in use of a file and its nodes.
    pub fn names_of(&self, file: &str) -> Vec<String> {
        let names = self.meshes.keys();
        let mut names: Vec<_> = names.filter(|n| split_node(n).0 == file).cloned().collect();
        names.sort();
        names
    }

    pub fn insert_texture(&mut self, name: &str, texture: Arc<GpuTexture>) {
        self.textures.insert(name.to_string(), texture);
    }

    pub fn texture(&self, name: &str) -> Option<&Arc<GpuTexture>> {
        self.textures.get(name)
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
        let mesh = self.meshes.get(name).or_else(|| self.meshes.get("cube"));
        mesh.map(Arc::as_ref)
    }
}

/// Corners from the lower left one, against the clock.
fn push_quad(verts: &mut Vec<MeshVertex>, indices: &mut Vec<u32>, p: [[f32; 3]; 4], n: [f32; 3]) {
    const UVS: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let base = verts.len() as u32;
    for (pos, uv) in p.into_iter().zip(UVS) {
        verts.push(MeshVertex { pos, normal: n, uv });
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

/// A bar along every edge of the boxes, relative to the middle of the first one.
pub(crate) fn build_frames(boxes: &[Outline]) -> (Vec<MeshVertex>, Vec<u32>) {
    const THICKNESS: f32 = 0.045;
    let (bar, bar_indices) = build_cube();
    let mut v = Vec::with_capacity(12 * bar.len() * boxes.len());
    let mut i = Vec::with_capacity(12 * bar_indices.len() * boxes.len());
    let vec = |[x, y, z]: [f32; 3]| Vec3::new(x, y, z);
    for edge in 0..12 * boxes.len() {
        let (outline, axis, nth) = (&boxes[edge / 12], edge % 3, edge / 3);
        let side = |bit: usize| if nth >> bit & 1 == 0 { -1.0 } else { 1.0 };
        let half = outline.half.to_array();
        let (mut middle, mut size) = ([0.0; 3], [THICKNESS; 3]);
        size[axis] += 2.0 * half[axis];
        for (bit, k) in [(axis + 1) % 3, (axis + 2) % 3].into_iter().enumerate() {
            middle[k] = side(bit) * half[k];
        }
        let center = (outline.center - boxes[0].center).as_vec3();
        let base = v.len() as u32;
        v.extend(bar.iter().map(|corner| {
            let at = vec(middle) + vec(corner.pos) * vec(size);
            MeshVertex {
                pos: (center + outline.rotation.rotate_vec3(at)).to_array(),
                normal: outline.rotation.rotate_vec3(vec(corner.normal)).to_array(),
                uv: corner.uv,
            }
        }));
        i.extend(bar_indices.iter().map(|k| base + k));
    }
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

/// Ball, or a capsule whose halves are moved up and down by `apart`.
fn build_sphere(segs: u32, rings: u32, apart: f32) -> (Vec<MeshVertex>, Vec<u32>) {
    let mut v = Vec::new();
    let mut i = Vec::new();
    let mut circles: Vec<(u32, f32)> = (0..=rings).map(|r| (r, 0.0)).collect();
    if apart > 0.0 {
        // Both halves have the circle in the middle.
        let upper = (0..=rings / 2).map(|r| (r, apart));
        circles = upper
            .chain((rings / 2..=rings).map(|r| (r, -apart)))
            .collect();
    }
    for &(r, shift) in &circles {
        let theta = (r as f32 / rings as f32) * PI;
        let (st, ct) = theta.sin_cos();
        for s in 0..=segs {
            let phi = (s as f32 / segs as f32) * TAU;
            let (sp, cp) = phi.sin_cos();
            let n = [st * cp, ct, st * sp];
            v.push(MeshVertex {
                pos: [n[0] * 0.5, n[1] * 0.5 + shift, n[2] * 0.5],
                normal: n,
                // Along the outline from the top, and around so that writing reads from outside.
                uv: [
                    1.0 - s as f32 / segs as f32,
                    (theta * 0.5 + apart - shift) / (FRAC_PI_2 + 2.0 * apart),
                ],
            });
        }
    }
    let stride = segs + 1;
    for r in 0..circles.len() as u32 - 1 {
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
        let ends = [s, s + 1].map(|s| s as f32 / segs as f32);
        let [(s0, c0), (s1, c1)] = ends.map(|end| (end * TAU).sin_cos());
        let base = v.len() as u32;
        for (at, y, [x, z]) in [
            (ends[0], -0.5, [c0, s0]),
            (ends[1], -0.5, [c1, s1]),
            (ends[1], 0.5, [c1, s1]),
            (ends[0], 0.5, [c0, s0]),
        ] {
            v.push(MeshVertex {
                pos: [x * 0.5, y, z * 0.5],
                normal: [x, 0.0, z],
                uv: [1.0 - at, 0.5 - y],
            });
        }
        i.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);

        // A triangle of the top and one of the bottom.
        for (y, rim) in [(0.5, [[c1, s1], [c0, s0]]), (-0.5, [[c0, s0], [c1, s1]])] {
            let base = v.len() as u32;
            for [x, z] in [[0.0, 0.0], rim[0], rim[1]] {
                v.push(MeshVertex {
                    pos: [x * 0.5, y, z * 0.5],
                    normal: [0.0, y * 2.0, 0.0],
                    uv: [0.5 + x * 0.5, 0.5 + z * y],
                });
            }
            i.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }
    (v, i)
}

fn build_pyramid() -> (Vec<MeshVertex>, Vec<u32>) {
    const UVS: [[f32; 2]; 3] = [[0.0, 1.0], [1.0, 1.0], [0.5, 0.0]];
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
        for (p, uv) in [a, b, top].into_iter().zip(UVS) {
            v.push(MeshVertex {
                pos: p.to_array(),
                normal: n_top.to_array(),
                uv,
            });
        }
        i.extend_from_slice(&[base, base + 1, base + 2]);

        let n_bot = (a - b).cross(bot - b).normalize();
        let base2 = v.len() as u32;
        for (p, uv) in [b, a, bot].into_iter().zip(UVS) {
            v.push(MeshVertex {
                pos: p.to_array(),
                normal: n_bot.to_array(),
                uv,
            });
        }
        i.extend_from_slice(&[base2, base2 + 1, base2 + 2]);
    }
    (v, i)
}
