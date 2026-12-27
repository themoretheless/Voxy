//! Flat pictures over what is already drawn, the farthest first.

use crate::renderer::{DEPTH_FORMAT, HDR_FORMAT, compile_wgsl};
use crate::texture::make_sampler;
use crate::{GpuContext, GpuTexture, MeshPool, RenderCamera};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use v2_assets::{Sampler, Wrap};
use v2_ecs::{Decal, Inactive, TransformComponent, TriggerDecal, World};
use v2_math::{Aabb, ByteBuf, Color, Frustum, Mat4, Vec3};

const VERTEX_SIZE: usize = 36;

/// Two triangles against the clock, with the corner at 0, 0 on the lower left.
const CORNERS: [[f32; 2]; 6] = [
    [0.0, 0.0],
    [1.0, 0.0],
    [1.0, 1.0],
    [0.0, 0.0],
    [1.0, 1.0],
    [0.0, 1.0],
];

pub(crate) struct DecalPass {
    pipe: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white: Arc<GpuTexture>,
    /// Bind groups of the last picture by the address of their texture, which they keep.
    groups: HashMap<usize, (Arc<GpuTexture>, wgpu::BindGroup)>,
    vertices: wgpu::Buffer,
}

#[derive(Default)]
pub(crate) struct DecalDraws {
    /// Vertices with the address of their texture.
    batches: Vec<(usize, Range<u32>)>,
    pub count: u32,
}

impl DecalPass {
    pub fn new(
        gpu: &GpuContext,
        frame: &wgpu::BindGroupLayout,
        layout: &wgpu::BindGroupLayout,
        white: &Arc<GpuTexture>,
    ) -> Result<Self, String> {
        let device = &gpu.device;
        let shader = compile_wgsl(device, "decal.wgsl")?;
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("decal_layout"),
            bind_group_layouts: &[Some(frame), Some(layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4];
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("decal_pipe"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_SIZE as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                // Far away the wall behind it has the same depth.
                bias: wgpu::DepthBiasState {
                    constant: -4,
                    slope_scale: -1.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let how = Sampler {
            wrap: [Wrap::Clamp; 2],
            ..Sampler::default()
        };
        Ok(Self {
            pipe,
            layout: layout.clone(),
            sampler: make_sampler(device, &how),
            white: white.clone(),
            groups: HashMap::new(),
            vertices: make_vertices(device, 64 * VERTEX_SIZE as u64),
        })
    }

    /// `templates` also shows what zones would leave behind.
    pub fn prepare(
        &mut self,
        gpu: &GpuContext,
        pool: &MeshPool,
        world: &World,
        camera: &RenderCamera,
        view: &Frustum,
        templates: bool,
    ) -> DecalDraws {
        let mut found: Vec<(f32, usize, [Vec3; 3], Color)> = Vec::new();
        let mut used: HashMap<usize, &Arc<GpuTexture>> = HashMap::new();
        let mut add = |e, decal: &Decal| {
            let strength = decal.strength();
            let Some(tr) = world.get::<TransformComponent>(e) else {
                return;
            };
            if strength <= 0.0 || world.has::<Inactive>(e) {
                return;
            }
            let origin = (tr.position - camera.position).as_vec3();
            let place = Mat4::from_trs(origin, tr.rotation, tr.scale);
            let half = Vec3::new(decal.size.x * 0.5, decal.size.y * 0.5, 0.001);
            if !view.sees(&place, Aabb::from_center_half(Vec3::ZERO, half)) {
                return;
            }
            let texture = match &decal.texture[..] {
                "" => None,
                name => pool.texture(name),
            };
            let texture = texture.unwrap_or(&self.white);
            let key = Arc::as_ptr(texture).addr();
            used.insert(key, texture);
            let corner = |x, y| place.transform_point(Vec3::new(x * half.x, y * half.y, half.z));
            let start = corner(-1.0, -1.0);
            let sides = [corner(1.0, -1.0) - start, corner(-1.0, 1.0) - start];
            let c = decal.color;
            let color = Color::rgba(c.r, c.g, c.b, c.a * strength);
            found.push((origin.length_sq(), key, [start, sides[0], sides[1]], color));
        };
        for (e, decal) in world.iter::<Decal>() {
            add(e, decal);
        }
        if templates {
            for (e, template) in world.iter::<TriggerDecal>() {
                add(e, &template.decal());
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));

        self.groups.retain(|key, _| used.contains_key(key));
        for (key, texture) in used {
            if self.groups.contains_key(&key) {
                continue;
            }
            let desc = wgpu::BindGroupDescriptor {
                label: Some("decal_bg"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&texture.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            };
            let group = gpu.device.create_bind_group(&desc);
            self.groups.insert(key, (texture.clone(), group));
        }

        let mut bytes = ByteBuf::with_capacity(found.len() * CORNERS.len() * VERTEX_SIZE);
        let mut batches: Vec<(usize, Range<u32>)> = Vec::new();
        for (i, (_, key, [start, right, up], color)) in found.iter().enumerate() {
            for [x, y] in CORNERS {
                bytes.push_f32_array((*start + *right * x + *up * y).to_array());
                bytes.push_f32_array([x, 1.0 - y]);
                bytes.push_color(*color);
            }
            let end = (i + 1) * CORNERS.len();
            match batches.last_mut().filter(|b| b.0 == *key) {
                Some(batch) => batch.1.end = end as u32,
                None => batches.push((*key, (end - CORNERS.len()) as u32..end as u32)),
            }
        }
        if self.vertices.size() < bytes.len() as u64 {
            let size = (bytes.len() as u64).next_power_of_two();
            self.vertices = make_vertices(&gpu.device, size);
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.vertices, 0, bytes.as_bytes());
        }
        let count = found.len() as u32;
        DecalDraws { batches, count }
    }

    /// Needs the frame at group 0.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, draws: &DecalDraws) {
        if draws.batches.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipe);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        for (key, vertices) in &draws.batches {
            pass.set_bind_group(1, &self.groups[key].1, &[]);
            pass.draw(vertices.clone(), 0..1);
        }
    }
}

fn make_vertices(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("decal_vb"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
