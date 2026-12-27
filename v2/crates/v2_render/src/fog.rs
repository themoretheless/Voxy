//! Boxes of fog, laid over the finished picture one after the other.

use crate::renderer::{HDR_FORMAT, compile_wgsl};
use crate::{GpuContext, RenderCamera};
use v2_ecs::{FogVolume, Inactive, TransformComponent, World};
use v2_math::{Aabb, ByteBuf, Frustum, Mat4, Vec3, Vec4};

const MAX_BOXES: usize = 8;
const BOX_SIZE: u64 = 64;

pub(crate) struct FogPass {
    pipe: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    boxes: wgpu::Buffer,
    group: Option<wgpu::BindGroup>,
}

/// Parts of the picture, those of the farthest box first: x, y, width and height.
pub(crate) type FogAreas = Vec<[u32; 4]>;

impl FogPass {
    pub fn new(gpu: &GpuContext, frame: &wgpu::BindGroupLayout) -> Result<Self, String> {
        let device = &gpu.device;
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fog_bgl"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fog_layout"),
            bind_group_layouts: &[Some(frame), Some(&layout)],
            immediate_size: 0,
        });
        let shader = compile_wgsl(device, "fog.wgsl")?;
        let part = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fog_pipe"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: Some(wgpu::BlendState {
                        color: part(wgpu::BlendFactor::One, wgpu::BlendFactor::SrcAlpha),
                        alpha: part(wgpu::BlendFactor::Zero, wgpu::BlendFactor::One),
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let boxes = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fog_boxes"),
            size: MAX_BOXES as u64 * BOX_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            pipe,
            layout,
            boxes,
            group: None,
        })
    }

    /// The next picture has another depth buffer.
    pub fn forget_depth(&mut self) {
        self.group = None;
    }

    pub fn prepare(
        &mut self,
        gpu: &GpuContext,
        world: &World,
        camera: &RenderCamera,
        view_proj: &Mat4,
        size: [u32; 2],
        depth: &wgpu::TextureView,
    ) -> FogAreas {
        let frustum = Frustum::new(view_proj);
        let unit = Aabb::from_center_half(Vec3::ZERO, Vec3::ONE);
        let mut found: Vec<([f32; 2], Vec3, [u32; 4], ByteBuf)> = Vec::new();
        for (e, fog) in world.iter::<FogVolume>() {
            let place = world.get::<TransformComponent>(e);
            let Some(tr) = place.filter(|_| fog.extinction > 0.0 && !world.has::<Inactive>(e))
            else {
                continue;
            };
            let center = (tr.position - camera.position).as_vec3();
            let half = (fog.size * tr.scale).abs() * 0.5;
            let place = Mat4::from_trs(center, tr.rotation, half);
            let Some(area) = area_of(&(*view_proj * place), size) else {
                continue;
            };
            if !frustum.sees(&place, unit) {
                continue;
            }
            let turn = tr.rotation.conjugate();
            let apart = (turn.rotate_vec3(center).abs() - half).max(Vec3::ZERO);
            let mut bytes = ByteBuf::with_capacity(BOX_SIZE as usize);
            bytes.push_vec4(center.extend(fog.extinction));
            bytes.push_vec4(half.extend(fog.albedo));
            bytes.push_vec4(Vec4::new(turn.x, turn.y, turn.z, turn.w));
            bytes.push_vec4(Vec4::new(fog.asymmetry, fog.samples as f32, 0.0, 0.0));
            found.push(([apart.length(), center.length()], center, area, bytes));
        }
        // The box around the camera is the nearest one, wherever its middle is.
        found.sort_by(|a, b| {
            let by_gap = b.0[0].total_cmp(&a.0[0]);
            by_gap.then(b.0[1].total_cmp(&a.0[1]))
        });
        found.drain(..found.len().saturating_sub(MAX_BOXES));
        for (i, (.., bytes)) in found.iter().enumerate() {
            let at = i as u64 * BOX_SIZE;
            gpu.queue.write_buffer(&self.boxes, at, bytes.as_bytes());
        }
        if !found.is_empty() && self.group.is_none() {
            let desc = wgpu::BindGroupDescriptor {
                label: Some("fog_bg"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.boxes.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(depth),
                    },
                ],
            };
            self.group = Some(gpu.device.create_bind_group(&desc));
        }
        found.into_iter().map(|(_, _, area, _)| area).collect()
    }

    /// Needs the frame at group 0.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, areas: &FogAreas) {
        let Some(group) = &self.group else {
            return;
        };
        pass.set_pipeline(&self.pipe);
        pass.set_bind_group(1, group, &[]);
        for (i, &[x, y, w, h]) in areas.iter().enumerate() {
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(0..3, i as u32..i as u32 + 1);
        }
    }
}

/// Where in the picture a box is, whose corners `to_clip` takes from -1 and 1.
fn area_of(to_clip: &Mat4, [width, height]: [u32; 2]) -> Option<[u32; 4]> {
    let (mut min, mut max) = ([1.0f32; 2], [-1.0f32; 2]);
    for corner in 0..8 {
        let side = |bit: u32| if corner >> bit & 1 == 0 { -1.0 } else { 1.0 };
        let p = to_clip.mul_vec4(Vec4::new(side(0), side(1), side(2), 1.0));
        if p.z <= 0.0 {
            // It reaches behind the camera.
            return Some([0, 0, width, height]);
        }
        for (i, v) in [p.x / p.w, p.y / p.w].into_iter().enumerate() {
            min[i] = min[i].min(v);
            max[i] = max[i].max(v);
        }
    }
    let pixel = |v: f32, size: u32| (v.clamp(-1.0, 1.0) * 0.5 + 0.5) * size as f32;
    let [x0, x1] = [min[0], max[0]].map(|v| pixel(v, width));
    let [y0, y1] = [max[1], min[1]].map(|v| pixel(-v, height));
    let (x, y) = (x0.floor() as u32, y0.floor() as u32);
    // What is too far away for the numbers here is nowhere, with its ends the wrong way round.
    let w = (x1.ceil() as u32).saturating_sub(x);
    let h = (y1.ceil() as u32).saturating_sub(y);
    (w > 0 && h > 0).then_some([x, y, w, h])
}
