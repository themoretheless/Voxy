//! What drawing models in a pose needs besides that of still ones.

use crate::GpuContext;
use crate::renderer::compile_wgsl;
use v2_assets::ModelData;
use v2_ecs::Palette;
use v2_math::{Aabb, ByteBuf, Vec3};
use wgpu::util::DeviceExt;

/// Position, normal, four joints and their shares.
const VERTEX_SIZE: usize = 36;
const BONE_SIZE: usize = 48;

/// Vertices of a model before any pose, in the order of the still ones.
#[derive(Debug)]
pub(crate) struct SkinnedVertices {
    pub buffer: wgpu::Buffer,
    /// For each joint the box around the vertices that it moves.
    pub reach: Vec<Option<Aabb>>,
}

impl SkinnedVertices {
    /// Nothing for models that cannot move.
    pub fn of(gpu: &GpuContext, model: &ModelData) -> Option<Self> {
        let bound = model.is_animated().then(|| model.bound())?.ok()?;
        let vertices = bound.parts.iter().map(Vec::len).sum::<usize>();
        let mut bytes = ByteBuf::with_capacity(vertices * VERTEX_SIZE);
        let mut reach: Vec<Option<Aabb>> = vec![None; bound.bones.len()];
        for vertex in bound.parts.iter().flatten() {
            let at = Vec3::from(vertex.position);
            for (&joint, _) in vertex.bones.iter().zip(vertex.weights).filter(|j| j.1 > 0) {
                let reach = &mut reach[usize::from(joint)];
                let b = reach.unwrap_or(Aabb::new(at, at));
                *reach = Some(Aabb::new(b.min.min(at), b.max.max(at)));
            }
            bytes.push_f32_array(vertex.position);
            bytes.push_f32_array(vertex.normal);
            bytes.push_u32(u32::from_le_bytes(vertex.bones));
            let [a, b, c, d] = vertex.weights.map(u32::from);
            bytes.push_u32(a | b << 16);
            bytes.push_u32(c | d << 16);
        }
        let desc = wgpu::util::BufferInitDescriptor {
            label: Some("skinned_vb"),
            contents: bytes.as_bytes(),
            usage: wgpu::BufferUsages::VERTEX,
        };
        Some(Self {
            buffer: gpu.device.create_buffer_init(&desc),
            reach,
        })
    }

    /// Holds the whole model in a pose: a vertex is between the places where its joints put it.
    pub fn bounds(&self, palette: &Palette) -> Aabb {
        let boxes = self
            .reach
            .iter()
            .zip(&palette.0)
            .filter_map(|(reach, joint)| {
                let reach = (*reach)?;
                let half = reach.half_extents();
                let row =
                    |r: [f32; 4]| r[0].abs() * half.x + r[1].abs() * half.y + r[2].abs() * half.z;
                let [x, y, z] = joint.rows.map(row);
                let center = joint.point(reach.center());
                Some(Aabb::from_center_half(center, Vec3::new(x, y, z)))
            });
        let all = boxes.reduce(|a, b| Aabb::new(a.min.min(b.min), a.max.max(b.max)));
        all.unwrap_or_default()
    }
}

/// The joints of all posed objects of a picture, one after the other.
pub(crate) struct SkinPass {
    pub shader: wgpu::ShaderModule,
    pub shadow_shader: wgpu::ShaderModule,
    pub layout: wgpu::BindGroupLayout,
    pub group: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    bytes: ByteBuf,
}

/// Place and normal come from here, all else from the still vertices.
pub(crate) const STILL: [wgpu::VertexAttribute; 2] = [
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x2,
        offset: 24,
        shader_location: 2,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Unorm16x4,
        offset: 32,
        shader_location: 3,
    },
];
const POSED: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 11 => Uint8x4, 12 => Unorm16x4];

pub(crate) fn posed_vertices() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: VERTEX_SIZE as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &POSED,
    }
}

impl SkinPass {
    pub fn new(gpu: &GpuContext) -> Result<Self, String> {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("palettes_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let (buffer, group) = make_palettes(device, &layout, 64 * BONE_SIZE as u64);
        Ok(Self {
            shader: compile_wgsl(device, "skinned_pbr.wgsl")?,
            shadow_shader: compile_wgsl(device, "shadow_skinned.wgsl")?,
            layout,
            group,
            buffer,
            bytes: ByteBuf::new(),
        })
    }

    pub fn begin(&mut self) {
        self.bytes.clear();
    }

    /// Adds the joints of an object and returns the place of the first one.
    pub fn add(&mut self, palette: &Palette) -> u32 {
        let first = self.bytes.len() / BONE_SIZE;
        for row in palette.0.iter().flat_map(|bone| bone.rows) {
            self.bytes.push_f32_array(row);
        }
        first as u32
    }

    pub fn upload(&mut self, gpu: &GpuContext) {
        if self.buffer.size() < self.bytes.len() as u64 {
            let size = (self.bytes.len() as u64).next_power_of_two();
            (self.buffer, self.group) = make_palettes(&gpu.device, &self.layout, size);
        }
        if !self.bytes.is_empty() {
            gpu.queue
                .write_buffer(&self.buffer, 0, self.bytes.as_bytes());
        }
    }
}

fn make_palettes(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    size: u64,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("palettes"),
        // Whole joints only.
        size: size.next_multiple_of(BONE_SIZE as u64),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("palettes_bg"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    (buffer, group)
}
