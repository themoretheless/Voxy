//! Draws all meshes of a picture. Whatever has the same triangles and the same picture on them is
//! one call, however many objects it is.

use crate::mesh::{GpuMesh, VERTEX_SIZE};
use crate::renderer::{compile_wgsl, make_pbr_pipeline, make_shadow_pipeline};
use crate::texture::make_sampler;
use crate::{GpuContext, GpuTexture, MeshPool};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use v2_assets::{ImageData, Sampler};
use v2_ecs::{Inactive, MaterialSource, MeshRenderer, TransformComponent, World};
use v2_math::{ByteBuf, Color, DVec3, Mat4, Vec3};

/// Three rows of the place, colour, glow with roughness, and metallic with cutoff and light.
const INSTANCE_SIZE: usize = 96;

/// Bits of the number of a pipeline.
const DOUBLE_SIDED: u8 = 1;
const CUTOUT: u8 = 2;

/// In the order in which they are drawn, so that alike ones are neighbours.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Look {
    pipe: u8,
    /// Texture with its sampler.
    binding: u32,
    mesh: u32,
    part: u32,
    casts: bool,
}

struct Batch {
    look: Look,
    instances: Range<u32>,
}

/// What an object adds to the looks of its mesh.
struct Object<'a> {
    place: Mat4,
    color: Color,
    glow: Vec3,
    /// Metallic and roughness.
    surface: [f32; 2],
    texture: Option<&'a Arc<GpuTexture>>,
    source: MaterialSource,
    lit: bool,
    casts: bool,
}

pub(crate) struct MeshPass {
    /// By `DOUBLE_SIDED` and `CUTOUT`.
    pipes: [wgpu::RenderPipeline; 4],
    shadow_pipes: [wgpu::RenderPipeline; 4],
    layout: wgpu::BindGroupLayout,
    white: Arc<GpuTexture>,
    /// By the address of the texture, which stays the same as long as it is in here.
    known: HashMap<(usize, Sampler), u32>,
    bindings: Vec<(Arc<GpuTexture>, wgpu::BindGroup)>,
    instances: wgpu::Buffer,
}

/// Meshes and draw calls of one picture.
pub(crate) struct MeshDraws<'a> {
    meshes: Vec<&'a GpuMesh>,
    batches: Vec<Batch>,
}

impl MeshDraws<'_> {
    pub fn count(&self) -> u32 {
        // Those that cast a shadow and those that do not are drawn together.
        let main = |look: Look| Look {
            casts: false,
            ..look
        };
        let pairs = self.batches.windows(2);
        let same = pairs.filter(|b| main(b[0].look) == main(b[1].look)).count();
        (self.batches.len() - same) as u32
    }
}

impl MeshPass {
    pub fn new(
        gpu: &GpuContext,
        frame: &wgpu::BindGroupLayout,
        shadow_frame: &wgpu::BindGroupLayout,
    ) -> Result<Self, String> {
        let device = &gpu.device;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("model_texture_bgl"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let pipeline_layout = |label, frame| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(frame), Some(&layout)],
                immediate_size: 0,
            })
        };
        let scene_layout = pipeline_layout("mesh_layout", frame);
        let shadow_layout = pipeline_layout("shadow_mesh_layout", shadow_frame);
        let vertex = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Unorm16x4
        ];
        let instance = wgpu::vertex_attr_array![
            4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4,
            9 => Float32x4
        ];
        let buffers = [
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
        ];
        let shader = compile_wgsl(device, "mesh_pbr.wgsl")?;
        let shadow_shader = compile_wgsl(device, "shadow_mesh.wgsl")?;
        let cull = |kind: u8| (kind & DOUBLE_SIDED == 0).then_some(wgpu::Face::Back);
        let pipe = |kind: u8| {
            let entry = match kind & CUTOUT {
                0 => "fs_main",
                _ => "fs_cutout",
            };
            make_pbr_pipeline(device, &scene_layout, &shader, entry, cull(kind), &buffers)
        };
        let shadow_pipe = |kind: u8| {
            let entry = (kind & CUTOUT != 0).then_some("fs_cutout");
            let layout = &shadow_layout;
            make_shadow_pipeline(device, layout, &shadow_shader, entry, cull(kind), &buffers)
        };
        let white = ImageData {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        };
        Ok(Self {
            pipes: [0, 1, 2, 3].map(pipe),
            shadow_pipes: [0, 1, 2, 3].map(shadow_pipe),
            layout,
            white: Arc::new(GpuTexture::new(gpu, &white)),
            known: HashMap::new(),
            bindings: Vec::new(),
            instances: make_instances(device, 64 * INSTANCE_SIZE as u64),
        })
    }

    /// Sorts everything to be drawn and sends it to the GPU. `extra` are meshes with a place and a
    /// colour in which they glow.
    pub fn prepare<'a>(
        &mut self,
        gpu: &GpuContext,
        pool: &'a MeshPool,
        world: &World,
        camera: DVec3,
        extra: impl Iterator<Item = (&'a GpuMesh, Mat4, Color)>,
    ) -> MeshDraws<'a> {
        self.forget_unused();
        let mut meshes: Vec<&GpuMesh> = Vec::new();
        let mut numbers: HashMap<*const GpuMesh, u32> = HashMap::new();
        let mut parts: Vec<(Look, [f32; INSTANCE_SIZE / 4])> = Vec::new();
        let mut last: Option<(&str, u32)> = None;
        for (entity, renderer) in world.iter::<MeshRenderer>() {
            if world.has::<Inactive>(entity) {
                continue;
            }
            let Some(place) = world.get::<TransformComponent>(entity) else {
                continue;
            };
            let number = match last {
                Some((name, number)) if name == renderer.mesh => number,
                _ => {
                    let Some(mesh) = pool.get(&renderer.mesh) else {
                        continue;
                    };
                    *numbers.entry(std::ptr::from_ref(mesh)).or_insert_with(|| {
                        meshes.push(mesh);
                        meshes.len() as u32 - 1
                    })
                }
            };
            last = Some((&renderer.mesh, number));
            let texture = match &renderer.texture[..] {
                "" => None,
                name => pool.texture(name),
            };
            let object = Object {
                place: place.to_transform().to_camera_relative_mat4(camera),
                color: renderer.base_color,
                glow: renderer.emissive,
                surface: [renderer.metallic, renderer.roughness],
                texture,
                source: renderer.material,
                lit: renderer.lit,
                casts: renderer.cast_shadows,
            };
            self.add(gpu, &object, number, meshes[number as usize], &mut parts);
        }
        for (mesh, place, color) in extra {
            meshes.push(mesh);
            let object = Object {
                place,
                color,
                glow: Vec3::new(color.r, color.g, color.b) * 4.5,
                surface: [0.0, 0.2],
                texture: None,
                source: MaterialSource::Own,
                lit: true,
                casts: false,
            };
            self.add(gpu, &object, meshes.len() as u32 - 1, mesh, &mut parts);
        }

        parts.sort_by_key(|(look, _)| *look);
        let mut bytes = ByteBuf::with_capacity(parts.len() * INSTANCE_SIZE);
        let mut batches: Vec<Batch> = Vec::new();
        for (i, (look, instance)) in parts.iter().enumerate() {
            let end = i as u32 + 1;
            match batches.last_mut().filter(|b| b.look == *look) {
                Some(batch) => batch.instances.end = end,
                None => batches.push(Batch {
                    look: *look,
                    instances: i as u32..end,
                }),
            }
            bytes.push_f32_array(*instance);
        }
        if self.instances.size() < bytes.len() as u64 {
            let size = (bytes.len() as u64).next_power_of_two();
            self.instances = make_instances(&gpu.device, size);
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.instances, 0, bytes.as_bytes());
        }
        MeshDraws { meshes, batches }
    }

    fn add(
        &mut self,
        gpu: &GpuContext,
        object: &Object,
        mesh: u32,
        from: &GpuMesh,
        out: &mut Vec<(Look, [f32; INSTANCE_SIZE / 4])>,
    ) {
        let m = &object.place.cols;
        for (i, part) in from.parts.iter().enumerate() {
            let material = &part.material;
            let has_say = object.source == MaterialSource::Model;
            let surface = material.surface.filter(|_| has_say);
            let [metallic, roughness] = surface.unwrap_or(object.surface);
            let glow = match has_say {
                true => object.glow + Vec3::from(material.emissive),
                false => object.glow,
            };
            let texture = object.texture.or(part.texture.as_ref());
            let color = object.color;
            let [r, g, b, a] = material.color;
            let color = [color.r * r, color.g * g, color.b * b, color.a * a];
            let is_cutout = material.cutoff.is_some()
                || part.has_alpha
                || color[3] <= 0.0
                || texture.is_some_and(|t| t.has_alpha);
            let look = Look {
                pipe: if material.double_sided {
                    DOUBLE_SIDED
                } else {
                    0
                } | if is_cutout { CUTOUT } else { 0 },
                binding: self.binding(gpu, texture, material.sampler),
                mesh,
                part: i as u32,
                casts: object.casts,
            };
            let mut instance = [0.0; INSTANCE_SIZE / 4];
            for (row, out) in instance[..12].chunks_exact_mut(4).enumerate() {
                out.copy_from_slice(&[m[0][row], m[1][row], m[2][row], m[3][row]]);
            }
            instance[12..16].copy_from_slice(&color);
            instance[16..20].copy_from_slice(&[glow.x, glow.y, glow.z, roughness]);
            let light = if object.lit { 1.0 } else { 0.0 };
            let cutoff = material.cutoff.unwrap_or(0.0);
            instance[20..23].copy_from_slice(&[metallic, cutoff, light]);
            out.push((look, instance));
        }
    }

    fn binding(
        &mut self,
        gpu: &GpuContext,
        texture: Option<&Arc<GpuTexture>>,
        sampler: Sampler,
    ) -> u32 {
        // Of a white picture nobody sees how it is read.
        let (texture, sampler) = match texture {
            Some(texture) => (texture, sampler),
            None => (&self.white, Sampler::default()),
        };
        let key = (Arc::as_ptr(texture).addr(), sampler);
        if let Some(&number) = self.known.get(&key) {
            return number;
        }
        let how = make_sampler(&gpu.device, &sampler);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("model_texture_bg"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&how),
                },
            ],
        });
        self.bindings.push((texture.clone(), group));
        let number = self.bindings.len() as u32 - 1;
        self.known.insert(key, number);
        number
    }

    /// Lets go of textures that nothing else has any more. The others are bound again when needed.
    fn forget_unused(&mut self) {
        let mut held: HashMap<usize, usize> = HashMap::new();
        for (texture, _) in &self.bindings {
            *held.entry(Arc::as_ptr(texture).addr()).or_default() += 1;
        }
        let is_unused =
            |(t, _): &(Arc<GpuTexture>, _)| Arc::strong_count(t) == held[&Arc::as_ptr(t).addr()];
        if self.bindings.iter().any(is_unused) {
            self.known.clear();
            self.bindings.clear();
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, draws: &MeshDraws) {
        self.run(pass, draws, &self.pipes, false);
    }

    pub fn draw_shadows(&self, pass: &mut wgpu::RenderPass<'_>, draws: &MeshDraws) {
        self.run(pass, draws, &self.shadow_pipes, true);
    }

    fn run(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        draws: &MeshDraws,
        pipes: &[wgpu::RenderPipeline; 4],
        only_casting: bool,
    ) {
        let mut now: Option<Look> = None;
        pass.set_vertex_buffer(1, self.instances.slice(..));
        let mut batches = draws.batches.iter().peekable();
        while let Some(Batch { look, instances }) = batches.next() {
            if only_casting && !look.casts {
                continue;
            }
            let mut instances = instances.clone();
            let is_same = |next: &Look| {
                Look {
                    casts: look.casts,
                    ..*next
                } == *look
            };
            if !only_casting && let Some(next) = batches.next_if(|next| is_same(&next.look)) {
                instances.end = next.instances.end;
            }
            let mesh = draws.meshes[look.mesh as usize];
            if now.is_none_or(|now| now.pipe != look.pipe) {
                pass.set_pipeline(&pipes[look.pipe as usize]);
            }
            if now.is_none_or(|now| now.binding != look.binding) {
                pass.set_bind_group(1, &self.bindings[look.binding as usize].1, &[]);
            }
            if now.is_none_or(|now| now.mesh != look.mesh) {
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            }
            now = Some(*look);
            let indices = mesh.parts[look.part as usize].indices.clone();
            pass.draw_indexed(indices, 0, instances);
        }
    }
}

fn make_instances(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("mesh_instances"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
