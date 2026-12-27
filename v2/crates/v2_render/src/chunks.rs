//! Draws the blocks of a world: chunks around the viewer and coarse ones further away.

use crate::GpuContext;
use crate::mesh_pass::View;
use crate::renderer::{compile_wgsl, make_pbr_pipeline, make_shadow_pipeline};
use std::collections::{BTreeMap, HashMap};
use v2_math::{Aabb, ByteBuf, Mat4, Quat, Vec3};
use v2_world::{ChunkMesh, ChunkPos, FAR_DROP, VoxelWorld, mesh_chunk};
use wgpu::util::DeviceExt;

const VERTEX_SIZE: usize = 64;
/// Place relative to the camera, the size of a cell and the local lights that reach it.
const INSTANCE_SIZE: usize = 24;

/// Level, 0 for chunks of single blocks, and position in chunks of that level.
type Key = (u8, ChunkPos);

struct GpuChunk {
    epoch: u64,
    /// Nothing when there is nothing to see.
    mesh: Option<Buffers>,
}

struct Buffers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    bounds: Aabb,
}

impl GpuChunk {
    fn new(gpu: &GpuContext, mesh: &ChunkMesh) -> Self {
        let epoch = mesh.epoch;
        if mesh.is_empty() {
            return Self { epoch, mesh: None };
        }
        let mut vertices = ByteBuf::with_capacity(mesh.vertices.len() * VERTEX_SIZE);
        let mut bounds = Aabb::new(Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in &mesh.vertices {
            vertices.push_f32_array(v.pos);
            vertices.push_f32_array(v.normal);
            vertices.push_f32_array(v.color);
            vertices.push_f32_array(v.pbr_ao);
            vertices.push_f32_array(v.emissive);
            let pos = Vec3::from(v.pos);
            (bounds.min, bounds.max) = (bounds.min.min(pos), bounds.max.max(pos));
        }
        let mut indices = ByteBuf::with_capacity(mesh.indices.len() * 4);
        for &index in &mesh.indices {
            indices.push_u32(index);
        }
        let buffer = |label, bytes: &ByteBuf, usage| {
            gpu.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: bytes.as_bytes(),
                    usage,
                })
        };
        let mesh = Some(Buffers {
            vertices: buffer("voxel_vb", &vertices, wgpu::BufferUsages::VERTEX),
            indices: buffer("voxel_ib", &indices, wgpu::BufferUsages::INDEX),
            count: mesh.indices.len() as u32,
            bounds,
        });
        Self { epoch, mesh }
    }
}

pub(crate) struct ChunkPass {
    pipe: wgpu::RenderPipeline,
    shadow_pipe: wgpu::RenderPipeline,
    chunks: BTreeMap<Key, GpuChunk>,
    /// Made for a window that is not entered yet.
    ahead: HashMap<(Key, u64), GpuChunk>,
    instances: wgpu::Buffer,
    /// Chunks meshed for the last picture.
    pub meshed: u32,
}

/// What of the chunks is in one picture.
#[derive(Default)]
pub(crate) struct ChunkDraws<'a> {
    seen: Vec<(u32, &'a Buffers)>,
    casting: Vec<(u32, &'a Buffers)>,
}

impl ChunkDraws<'_> {
    pub fn count(&self) -> u32 {
        self.seen.len() as u32
    }

    pub fn quads(&self) -> u32 {
        self.seen.iter().map(|(_, mesh)| mesh.count / 6).sum()
    }
}

impl ChunkPass {
    pub fn new(
        gpu: &GpuContext,
        frame: &wgpu::BindGroupLayout,
        shadow_frame: &wgpu::BindGroupLayout,
    ) -> Result<Self, String> {
        let device = &gpu.device;
        let layout = |label, frame| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(frame)],
                immediate_size: 0,
            })
        };
        let vertex = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4, 4 => Float32x3
        ];
        let instance = wgpu::vertex_attr_array![5 => Float32x4, 6 => Uint32x2];
        let buffers = |vertex| {
            [
                Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_SIZE as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: vertex,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_SIZE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &instance,
                }),
            ]
        };
        let back = Some(wgpu::Face::Back);
        let shader = compile_wgsl(device, "voxel_pbr.wgsl")?;
        let shadow_shader = compile_wgsl(device, "shadow_voxel.wgsl")?;
        let scene = layout("voxel_layout", frame);
        let shadow = layout("shadow_voxel_layout", shadow_frame);
        let (all, place) = (buffers(&vertex), buffers(&vertex[..1]));
        Ok(Self {
            pipe: make_pbr_pipeline(device, &scene, &shader, "vs_main", "fs_main", back, &all),
            shadow_pipe: make_shadow_pipeline(
                device,
                &shadow,
                &shadow_shader,
                "vs_main",
                None,
                back,
                &place,
            ),
            chunks: BTreeMap::new(),
            ahead: HashMap::new(),
            instances: make_instances(device, 64),
            meshed: 0,
        })
    }

    /// Chunks that are there and have something to show.
    pub fn count(&self) -> u32 {
        self.chunks.values().filter(|c| c.mesh.is_some()).count() as u32
    }

    pub fn clear(&mut self) {
        self.chunks.clear();
        self.ahead.clear();
    }

    pub fn forget_ahead(&mut self) {
        self.ahead.clear();
    }

    pub fn upload_ahead(&mut self, gpu: &GpuContext, level: u8, mesh: &ChunkMesh) {
        let key = ((level, mesh.pos), mesh.epoch);
        self.ahead.insert(key, GpuChunk::new(gpu, mesh));
    }

    /// Takes over what has changed in the world.
    pub fn sync(&mut self, gpu: &GpuContext, voxels: &VoxelWorld) {
        self.meshed = 0;
        self.chunks.retain(|&(level, pos), _| match level {
            0 => voxels.is_seen(pos),
            _ => voxels.far_chunk(level, pos).is_some(),
        });
        for (pos, chunk) in voxels.seen_chunks() {
            let key = (0, pos);
            if self.is_new(key, chunk.epoch)
                && let Some(mesh) = mesh_chunk(voxels, pos)
            {
                self.meshed += 1;
                self.chunks.insert(key, GpuChunk::new(gpu, &mesh));
            }
        }
        for (pos, far) in voxels.far_chunks() {
            let key = (far.level, pos);
            if self.is_new(key, far.mesh.epoch) {
                self.chunks.insert(key, GpuChunk::new(gpu, &far.mesh));
            }
        }
        let size = (self.chunks.len() * INSTANCE_SIZE) as u64;
        if self.instances.size() < size {
            self.instances = make_instances(&gpu.device, size.next_power_of_two());
        }
    }

    /// Whether a chunk still has to be uploaded.
    fn is_new(&mut self, key: Key, epoch: u64) -> bool {
        if self.chunks.get(&key).is_some_and(|c| c.epoch == epoch) {
            return false;
        }
        match self.ahead.remove(&(key, epoch)) {
            Some(chunk) => {
                self.chunks.insert(key, chunk);
                false
            }
            None => true,
        }
    }

    /// Finds the chunks that the camera and the sun see.
    pub fn collect(&self, gpu: &GpuContext, view: &View) -> ChunkDraws<'_> {
        let mut draws = ChunkDraws::default();
        let mut bytes = ByteBuf::with_capacity(self.chunks.len() * INSTANCE_SIZE);
        let mut count = 0;
        for (&(level, pos), chunk) in &self.chunks {
            let Some(mesh) = &chunk.mesh else { continue };
            let size = (1 << level) as f32;
            let mut origin = pos.origin_world().as_dvec3() * size as f64;
            if level > 0 {
                origin.y -= FAR_DROP as f64;
            }
            let place = (origin - view.position).as_vec3();
            let shape = Mat4::from_trs(place, Quat::IDENTITY, Vec3::splat(size));
            let is_seen = view.sees(&view.camera, &shape, mesh.bounds);
            let casts = (view.sun).is_some_and(|sun| view.sees(&sun, &shape, mesh.bounds));
            if is_seen {
                draws.seen.push((count, mesh));
            }
            if casts {
                draws.casting.push((count, mesh));
            }
            if is_seen || casts {
                bytes.push_vec4(place.extend(size));
                let lights = view.lights.reaching(&shape, mesh.bounds);
                lights.iter().for_each(|&bits| bytes.push_u32(bits));
                count += 1;
            }
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.instances, 0, bytes.as_bytes());
        }
        draws
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, draws: &ChunkDraws) {
        self.run(pass, &self.pipe, &draws.seen);
    }

    pub fn draw_shadows(&self, pass: &mut wgpu::RenderPass<'_>, draws: &ChunkDraws) {
        self.run(pass, &self.shadow_pipe, &draws.casting);
    }

    fn run(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipe: &wgpu::RenderPipeline,
        meshes: &[(u32, &Buffers)],
    ) {
        pass.set_pipeline(pipe);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for &(place, mesh) in meshes {
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.count, 0, place..place + 1);
        }
    }
}

fn make_instances(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("voxel_instances"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
