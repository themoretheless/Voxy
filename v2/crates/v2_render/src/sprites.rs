//! Draws sprites and maps of tiles over the finished picture. Only what is solid in front of them
//! hides them; among themselves their order decides.

use crate::renderer::{DEPTH_FORMAT, compile_wgsl};
use crate::texture::make_sampler;
use crate::{GpuContext, GpuTexture, MeshPool};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use v2_assets::{ImageData, Sampler, Wrap};
use v2_ecs::{Entity, Inactive, Sprite, SpriteAnimation, Tilemap, TransformComponent, World};
use v2_math::{Aabb, ByteBuf, Color, DVec3, Frustum, Mat4, Vec2, Vec3};
use wgpu::util::DeviceExt;

/// Position, corner and tile.
const VERTEX_SIZE: usize = 32;
/// Origin, right, up, cut and colour.
const INSTANCE_SIZE: usize = 68;

/// Layer, order, who it is and whether it is a map.
type Key = (i32, i32, Entity, bool);

struct Quads {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl Quads {
    /// Each is a place and the corners of a tile.
    fn new(gpu: &GpuContext, quads: impl Iterator<Item = (Vec2, [Vec2; 2])>) -> Self {
        let (mut vertices, mut indices) = (ByteBuf::default(), ByteBuf::default());
        let mut count = 0;
        for (at, [min, max]) in quads {
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                vertices.push_vec2(at + Vec2::new(x, y));
                vertices.push_vec2(Vec2::new(x, 1.0 - y));
                vertices.push_f32_array([min.x, min.y, max.x, max.y]);
            }
            for i in [0, 1, 2, 0, 2, 3] {
                indices.push_u32(count / 6 * 4 + i);
            }
            count += 6;
        }
        let buffer = |label, bytes: &ByteBuf, usage| {
            let contents = bytes.as_bytes();
            let descriptor = wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            };
            gpu.device.create_buffer_init(&descriptor)
        };
        Self {
            vertices: buffer("sprite_vb", &vertices, wgpu::BufferUsages::VERTEX),
            indices: buffer("sprite_ib", &indices, wgpu::BufferUsages::INDEX),
            count,
        }
    }
}

struct Map {
    from: Tilemap,
    quads: Quads,
}

/// One call. Sprites have no map.
struct Batch {
    map: Option<Entity>,
    texture: usize,
    instances: Range<u32>,
}

pub(crate) struct SpritePass {
    shader: wgpu::ShaderModule,
    frame: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    pipes: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    white: Arc<GpuTexture>,
    /// By the address of the texture, which stays the same as long as it is in here.
    bindings: HashMap<usize, (Arc<GpuTexture>, wgpu::BindGroup)>,
    quad: Quads,
    maps: HashMap<Entity, Map>,
    instances: wgpu::Buffer,
    batches: Vec<Batch>,
}

impl SpritePass {
    pub fn new(gpu: &GpuContext, frame: &wgpu::BindGroupLayout) -> Result<Self, String> {
        let device = &gpu.device;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite_texture_bgl"),
            entries: &[entry(0, texture), entry(1, sampler)],
        });
        // Large pixels stay sharp, small ones do not flicker.
        let how = Sampler {
            wrap: [Wrap::Clamp; 2],
            linear_mag: false,
            linear_min: true,
            linear_mip: true,
            mips: true,
            anisotropy: 1,
        };
        let white = ImageData {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        };
        let whole = [Vec2::ZERO, Vec2::ONE];
        Ok(Self {
            shader: compile_wgsl(device, "sprite.wgsl")?,
            frame: frame.clone(),
            layout,
            pipes: HashMap::new(),
            sampler: make_sampler(device, &how),
            white: Arc::new(GpuTexture::new(gpu, &white)),
            bindings: HashMap::new(),
            quad: Quads::new(gpu, std::iter::once((Vec2::ZERO, whole))),
            maps: HashMap::new(),
            instances: make_instances(device, 64 * INSTANCE_SIZE as u64),
            batches: Vec::new(),
        })
    }

    fn ensure_pipe(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.pipes.contains_key(&format) {
            return;
        }
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite_layout"),
            bind_group_layouts: &[Some(&self.frame), Some(&self.layout)],
            immediate_size: 0,
        });
        let vertex = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];
        let instance = wgpu::vertex_attr_array![
            3 => Float32x3, 4 => Float32x3, 5 => Float32x3, 6 => Float32x4, 7 => Float32x4
        ];
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite_pipe"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: VERTEX_SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &vertex,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: INSTANCE_SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance,
                    }),
                ],
            },
            // The back can be seen as well.
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.pipes.insert(format, pipe);
    }

    /// Sorts what `view` shows and sends it to the GPU. Returns the number of draw calls.
    pub fn prepare(
        &mut self,
        gpu: &GpuContext,
        pool: &MeshPool,
        world: &World,
        camera: DVec3,
        view: &Frustum,
    ) -> u32 {
        self.batches.clear();
        let mut all: Vec<(Key, &str, [f32; INSTANCE_SIZE / 4])> = Vec::new();
        let place = |entity| {
            let tr = world.get::<TransformComponent>(entity)?;
            (!world.has::<Inactive>(entity)).then_some(tr)
        };
        // `size` is that of a quad or of the whole map in quads.
        let instance = |corners: [DVec3; 4], size: Vec2, [min, max]: [Vec2; 2], color: Color| {
            let [a, right, c, up] = corners.map(|p| (p - camera).as_vec3());
            let around = Aabb::from_center_half((a + c) * 0.5, box_of([a, right, c, up]));
            if !view.sees(&Mat4::IDENTITY, around) {
                return None;
            }
            let (right, up) = ((right - a) / size.x, (up - a) / size.y);
            let mut out = [0.0; INSTANCE_SIZE / 4];
            out[..3].copy_from_slice(&[a.x, a.y, a.z]);
            out[3..6].copy_from_slice(&[right.x, right.y, right.z]);
            out[6..9].copy_from_slice(&[up.x, up.y, up.z]);
            out[9..13].copy_from_slice(&[min.x, min.y, max.x, max.y]);
            out[13..].copy_from_slice(&[color.r, color.g, color.b, color.a]);
            Some(out)
        };
        for (entity, sprite) in world.iter::<Sprite>() {
            let Some(tr) = place(entity) else { continue };
            let uv = sprite.uv(world.get::<SpriteAnimation>(entity));
            if let Some(out) = instance(sprite.corners(tr), Vec2::ONE, uv, sprite.color) {
                let key = (sprite.layer, sprite.order, entity, false);
                all.push((key, &sprite.texture, out));
            }
        }
        self.maps.retain(|&e, _| world.has::<Tilemap>(e));
        for (entity, map) in world.iter::<Tilemap>() {
            let Some(tr) = place(entity) else { continue };
            let size = Vec2::new(map.width as f32, map.height as f32);
            let whole = [Vec2::ZERO, Vec2::ONE];
            if let Some(out) = instance(map.corners(tr), size, whole, map.color)
                && self.has_tiles(gpu, entity, map)
            {
                let key = (map.layer, map.order, entity, true);
                all.push((key, &map.texture, out));
            }
        }
        // Without this every texture that was ever shown would stay.
        self.bindings.retain(|_, (t, _)| Arc::strong_count(t) > 1);
        if all.is_empty() {
            return 0;
        }
        all.sort_by_key(|(key, ..)| *key);

        let mut bytes = ByteBuf::with_capacity(all.len() * INSTANCE_SIZE);
        for (i, ((_, _, entity, is_map), texture, instance)) in all.into_iter().enumerate() {
            bytes.push_f32_array(instance);
            let texture = self.binding(gpu, pool.texture(texture));
            let map = is_map.then_some(entity);
            let (at, last) = (i as u32, self.batches.last_mut());
            match last.filter(|b| b.map.is_none() && map.is_none() && b.texture == texture) {
                Some(batch) => batch.instances.end = at + 1,
                None => self.batches.push(Batch {
                    map,
                    texture,
                    instances: at..at + 1,
                }),
            }
        }
        if self.instances.size() < bytes.len() as u64 {
            let size = (bytes.len() as u64).next_power_of_two();
            self.instances = make_instances(&gpu.device, size);
        }
        gpu.queue.write_buffer(&self.instances, 0, bytes.as_bytes());
        self.batches.len() as u32
    }

    /// Builds a map that is new or has changed. An empty one is not drawn.
    fn has_tiles(&mut self, gpu: &GpuContext, entity: Entity, map: &Tilemap) -> bool {
        // Colour, place and order are no part of the mesh, so a map can fade without a new one.
        let grid = |m: &Tilemap| [m.width, m.height, m.columns, m.rows];
        let is_same = |a: &Tilemap| grid(a) == grid(map) && a.tiles == map.tiles;
        if let Some(known) = self.maps.get(&entity).filter(|known| is_same(&known.from)) {
            return known.quads.count > 0;
        }
        let cells = map.cells().unwrap_or_default();
        let width = map.width.max(1);
        let quads = cells.iter().zip(0u32..).filter_map(|(tile, i)| {
            let at = Vec2::new((i % width) as f32, (i / width) as f32);
            tile.map(|tile| (at, map.uv(tile)))
        });
        let count = quads.clone().count();
        let quads = match count {
            // A buffer cannot be empty.
            0 => Quads {
                count: 0,
                ..Quads::new(gpu, std::iter::once((Vec2::ZERO, [Vec2::ZERO; 2])))
            },
            _ => Quads::new(gpu, quads),
        };
        let from = map.clone();
        self.maps.insert(entity, Map { from, quads });
        count > 0
    }

    fn binding(&mut self, gpu: &GpuContext, texture: Option<&Arc<GpuTexture>>) -> usize {
        let texture = texture.unwrap_or(&self.white);
        let key = Arc::as_ptr(texture).addr();
        self.bindings.entry(key).or_insert_with(|| {
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sprite_texture_bg"),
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
            });
            (texture.clone(), group)
        });
        key
    }

    /// Draws what was prepared over `target`.
    pub fn draw(
        &mut self,
        gpu: &GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::BindGroup,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        format: wgpu::TextureFormat,
    ) {
        if self.batches.is_empty() {
            return;
        }
        self.ensure_pipe(&gpu.device, format);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sprite_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipes[&format]);
        pass.set_bind_group(0, frame, &[]);
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for batch in &self.batches {
            let quads = batch.map.map_or(&self.quad, |e| &self.maps[&e].quads);
            pass.set_bind_group(1, &self.bindings[&batch.texture].1, &[]);
            pass.set_vertex_buffer(0, quads.vertices.slice(..));
            pass.set_index_buffer(quads.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..quads.count, 0, batch.instances.clone());
        }
    }
}

/// Half the size of the box around the corners of a parallelogram.
fn box_of([a, b, c, d]: [Vec3; 4]) -> Vec3 {
    let max = a.max(b).max(c).max(d);
    (max - a.min(b).min(c).min(d)) * 0.5
}

fn make_instances(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sprite_instances"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_is_built_again_only_for_other_tiles() {
        let gpu = GpuContext::new_headless().unwrap();
        let none = wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[],
        };
        let frame = gpu.device.create_bind_group_layout(&none);
        let mut pass = SpritePass::new(&gpu, &frame).unwrap();
        let e = World::new().spawn();
        let mut map = Tilemap::default();
        let mut vertices = |map: &Tilemap| {
            assert!(pass.has_tiles(&gpu, e, map));
            pass.maps[&e].quads.vertices.clone()
        };
        let first = vertices(&map);
        map.color.a = 0.5;
        map.order = 3;
        map.origin.x += 1.0;
        assert!(vertices(&map) == first);
        map.columns += 1;
        assert!(vertices(&map) != first);
    }
}
