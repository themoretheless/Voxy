//! Draws all meshes of a picture. Whatever has the same triangles and the same picture on them is
//! one call, however many objects it is.

use crate::lights::Lights;
use crate::mesh::{GpuMesh, GpuPart, VERTEX_SIZE};
use crate::renderer::{RenderOptions, compile_wgsl, make_pbr_pipeline, make_shadow_pipeline};
use crate::simplify::{choose_level, pixels_per_metre};
use crate::skin_pass::{STILL, SkinPass, posed_vertices};
use crate::texture::make_sampler;
use crate::{GpuContext, GpuTexture, MeshPool};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use v2_assets::{ImageData, Sampler};
use v2_ecs::{Entity, Inactive, MaterialSource, MeshRenderer, Palette, TransformComponent, World};
use v2_math::{Aabb, ByteBuf, Color, DVec3, Frustum, Mat4, Vec3};

/// Three rows of the place, colour, glow with roughness, metallic with cutoff, light and the first
/// joint, and the set of local lights.
const INSTANCE_SIZE: usize = 104;
type Instance = ([f32; 24], [u32; 2]);

/// Bits of the number of a pipeline.
const DOUBLE_SIDED: u8 = 1;
const CUTOUT: u8 = 2;
const SKINNED: u8 = 4;

/// In the order in which they are drawn, so that alike ones are neighbours.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Look {
    pipe: u8,
    /// Texture with its sampler.
    binding: u32,
    mesh: u32,
    part: u32,
    /// 0 for the mesh as it is, then coarser and coarser.
    level: u32,
    shown: Shown,
}

/// Where a part is drawn. What is drawn in one place is all beside each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Shown {
    Shadow,
    Both,
    Picture,
}

/// From where the meshes are looked at.
pub(crate) struct View<'a> {
    pub position: DVec3,
    pub forward: Vec3,
    pub near: f32,
    /// Height of the picture in pixels for a distance of one metre, or for any without perspective.
    pub pixels: f32,
    /// Without perspective.
    pub is_flat: bool,
    pub camera: Frustum,
    /// Nothing without shadows.
    pub sun: Option<Frustum>,
    pub lights: &'a Lights,
    pub options: RenderOptions,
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
    /// Place of its first joint, for one in a pose.
    joints: Option<u32>,
}

pub(crate) struct MeshPass {
    /// By `DOUBLE_SIDED`, `CUTOUT` and `SKINNED`.
    pipes: [wgpu::RenderPipeline; 8],
    shadow_pipes: [wgpu::RenderPipeline; 8],
    skins: SkinPass,
    pub layout: wgpu::BindGroupLayout,
    pub white: Arc<GpuTexture>,
    /// By the address of the texture, which stays the same as long as it is in here.
    known: HashMap<(usize, Sampler), u32>,
    bindings: Vec<(Arc<GpuTexture>, wgpu::BindGroup)>,
    instances: wgpu::Buffer,
    /// Coarseness of the parts of objects in the last picture, so that it does not go back and
    /// forth.
    levels: HashMap<(Entity, u32), usize>,
}

/// Meshes and draw calls of one picture.
pub(crate) struct MeshDraws<'a> {
    meshes: Vec<&'a GpuMesh>,
    batches: Vec<Batch>,
    /// Parts of objects outside of the picture.
    pub culled: u32,
}

impl View<'_> {
    pub fn sees(&self, from: &Frustum, place: &Mat4, bounds: Aabb) -> bool {
        !self.options.cull || from.sees(place, bounds)
    }

    /// The coarsest version of a part that looks the same from here.
    fn level(&self, place: &Mat4, part: &GpuPart, bounds: Aabb, before: Option<usize>) -> usize {
        if part.coarser.is_empty() || !self.options.lod {
            return 0;
        }
        let (center, half) = (bounds.center(), bounds.half_extents());
        let corners = [0, 1, 2, 3, 4, 5, 6, 7].map(|i: u32| {
            let side = |bit: u32| if i >> bit & 1 == 0 { -1.0 } else { 1.0 };
            place.transform_point(center + Vec3::new(side(0), side(1), side(2)) * half)
        });
        let pixels = match self.is_flat {
            true => Some(self.pixels),
            false => pixels_per_metre(&corners, self.forward, self.near, self.pixels),
        };
        let axes = place.cols[..3].iter().map(|c| Vec3::new(c[0], c[1], c[2]));
        let scale = axes.map(Vec3::length).fold(0.0, f32::max);
        pixels.map_or(0, |pixels| {
            choose_level(&part.errors, scale * pixels, before)
        })
    }
}

impl Object<'_> {
    fn instance(&self, part: &GpuPart, bounds: Aabb, lights: &Lights) -> Instance {
        let (m, material) = (&self.place.cols, &part.material);
        let has_say = self.source == MaterialSource::Model;
        let surface = material.surface.filter(|_| has_say);
        let [metallic, roughness] = surface.unwrap_or(self.surface);
        let glow = match has_say {
            true => self.glow + Vec3::from(material.emissive),
            false => self.glow,
        };
        let [r, g, b, a] = material.color;
        let color = self.color;
        let mut values = [0.0; 24];
        for (row, out) in values[..12].chunks_exact_mut(4).enumerate() {
            out.copy_from_slice(&[m[0][row], m[1][row], m[2][row], m[3][row]]);
        }
        values[12..16].copy_from_slice(&[color.r * r, color.g * g, color.b * b, color.a * a]);
        values[16..20].copy_from_slice(&[glow.x, glow.y, glow.z, roughness]);
        let light = if self.lit { 1.0 } else { 0.0 };
        let cutoff = material.cutoff.unwrap_or(0.0);
        let joints = self.joints.unwrap_or_default() as f32;
        values[20..24].copy_from_slice(&[metallic, cutoff, light, joints]);
        (values, lights.reaching(&self.place, bounds))
    }
}

/// The joints of an object, and the room that it takes with them. A pose that is not for this version
/// of the model is of no use.
fn pose_of<'a>(palette: Option<&'a Palette>, mesh: &GpuMesh) -> Option<(&'a Palette, Aabb)> {
    let vertices = mesh.skinned.as_ref()?;
    let palette = palette.filter(|p| p.0.len() == vertices.reach.len())?;
    Some((palette, vertices.bounds(palette)))
}

impl MeshDraws<'_> {
    /// Draw calls of the picture or of the shadows.
    fn calls(&self, without: Shown) -> Vec<(Look, Range<u32>)> {
        let mut calls: Vec<(Look, Range<u32>)> = Vec::new();
        for Batch { look, instances } in self.batches.iter().filter(|b| b.look.shown != without) {
            let shown = Shown::Both;
            let look = Look { shown, ..*look };
            match calls.last_mut().filter(|(last, _)| *last == look) {
                Some((_, all)) => all.end = instances.end,
                None => calls.push((look, instances.clone())),
            }
        }
        calls
    }

    fn indices(&self, look: &Look) -> Range<u32> {
        let part = &self.meshes[look.mesh as usize].parts[look.part as usize];
        let coarser = (look.level as usize).checked_sub(1);
        coarser.map_or(&part.indices, |i| &part.coarser[i]).clone()
    }

    /// Draw calls and triangles of the picture.
    pub fn count(&self) -> (u32, u32) {
        let calls = self.calls(Shown::Shadow);
        let triangles =
            |(look, all): &(Look, Range<u32>)| (self.indices(look).len() / 3 * all.len()) as u32;
        (calls.len() as u32, calls.iter().map(triangles).sum())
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
        let skins = SkinPass::new(gpu)?;
        // The last group is there for those in a pose only.
        let pipeline_layouts = |label, frame| {
            [2, 3].map(|groups| {
                let all = [Some(frame), Some(&layout), Some(&skins.layout)];
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(label),
                    bind_group_layouts: &all[..groups],
                    immediate_size: 0,
                })
            })
        };
        let scene_layouts = pipeline_layouts("mesh_layout", frame);
        let shadow_layouts = pipeline_layouts("shadow_mesh_layout", shadow_frame);
        let vertex = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Unorm16x4
        ];
        let instance = wgpu::vertex_attr_array![
            4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4,
            9 => Float32x4, 10 => Uint32x2
        ];
        let still = |attributes| wgpu::VertexBufferLayout {
            array_stride: VERTEX_SIZE as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes,
        };
        let instances = || wgpu::VertexBufferLayout {
            array_stride: INSTANCE_SIZE as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance,
        };
        let still_buffers = [Some(still(&vertex)), Some(instances())];
        let all_buffers = [
            Some(still(&STILL)),
            Some(instances()),
            Some(posed_vertices()),
        ];
        let shader = compile_wgsl(device, "mesh_pbr.wgsl")?;
        let shadow_shader = compile_wgsl(device, "shadow_mesh.wgsl")?;
        let (is_skinned, shown) = (|kind: u8| kind & SKINNED != 0, [0, 1, 2, 3, 4, 5, 6, 7]);
        let vertex_side = |kind: u8| match is_skinned(kind) {
            true => ("vs_skinned", &all_buffers[..]),
            false => ("vs_main", &still_buffers[..]),
        };
        let cull = |kind: u8| (kind & DOUBLE_SIDED == 0).then_some(wgpu::Face::Back);
        let pipe = |kind: u8| {
            let entry = match kind & CUTOUT {
                0 => "fs_main",
                _ => "fs_cutout",
            };
            let shader = if is_skinned(kind) {
                &skins.shader
            } else {
                &shader
            };
            let layout = &scene_layouts[usize::from(is_skinned(kind))];
            let (vertex, buffers) = vertex_side(kind);
            make_pbr_pipeline(device, layout, shader, vertex, entry, cull(kind), buffers)
        };
        let shadow_pipe = |kind: u8| {
            let entry = (kind & CUTOUT != 0).then_some("fs_cutout");
            let shader = match is_skinned(kind) {
                true => &skins.shadow_shader,
                false => &shadow_shader,
            };
            let layout = &shadow_layouts[usize::from(is_skinned(kind))];
            let (vertex, buffers) = vertex_side(kind);
            make_shadow_pipeline(device, layout, shader, vertex, entry, cull(kind), buffers)
        };
        let white = ImageData {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        };
        Ok(Self {
            pipes: shown.map(pipe),
            shadow_pipes: shown.map(shadow_pipe),
            skins,
            layout,
            white: Arc::new(GpuTexture::new(gpu, &white)),
            known: HashMap::new(),
            bindings: Vec::new(),
            instances: make_instances(device, 64 * INSTANCE_SIZE as u64),
            levels: HashMap::new(),
        })
    }

    /// Sorts everything to be drawn and sends it to the GPU. `extra` are meshes with a place and a
    /// colour in which they glow.
    pub fn prepare<'a>(
        &mut self,
        gpu: &GpuContext,
        pool: &'a MeshPool,
        world: &World,
        view: &View,
        extra: impl Iterator<Item = (&'a GpuMesh, Mat4, Color)>,
    ) -> MeshDraws<'a> {
        self.forget_unused();
        self.skins.begin();
        let mut meshes: Vec<&GpuMesh> = Vec::new();
        let mut numbers: HashMap<*const GpuMesh, u32> = HashMap::new();
        let mut parts: Vec<(Look, Instance)> = Vec::new();
        let before = std::mem::take(&mut self.levels);
        let mut culled = 0;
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
            let mut object = Object {
                place: place.to_transform().to_camera_relative_mat4(view.position),
                color: renderer.base_color,
                glow: renderer.emissive,
                surface: [renderer.metallic, renderer.roughness],
                texture,
                source: renderer.material,
                lit: renderer.lit,
                casts: renderer.cast_shadows,
                joints: None,
            };
            let mesh = meshes[number as usize];
            let pose = pose_of(world.get(entity), mesh);
            for (i, part) in mesh.parts.iter().enumerate() {
                let bounds = pose.map_or(part.bounds, |(_, bounds)| bounds);
                let is_seen = view.sees(&view.camera, &object.place, bounds);
                let mut suns = view.sun.iter().filter(|_| object.casts);
                let casts = suns.any(|sun| view.sees(sun, &object.place, bounds));
                culled += u32::from(!is_seen);
                let shown = match (is_seen, casts) {
                    (true, true) => Shown::Both,
                    (true, false) => Shown::Picture,
                    (false, true) => Shown::Shadow,
                    (false, false) => continue,
                };
                if let (Some((palette, _)), None) = (pose, object.joints) {
                    object.joints = Some(self.skins.add(palette));
                }
                let key = (entity, i as u32);
                let mut look = self.look(gpu, &object, part);
                // Holes would change their shape, also those of a picture of the object itself.
                let level = match look.pipe & CUTOUT {
                    0 => view.level(&object.place, part, bounds, before.get(&key).copied()),
                    _ => 0,
                };
                if !part.coarser.is_empty() {
                    self.levels.insert(key, level);
                }
                (look.mesh, look.part, look.level) = (number, i as u32, level as u32);
                look.shown = shown;
                parts.push((look, object.instance(part, bounds, view.lights)));
            }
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
                joints: None,
            };
            for part in &mesh.parts {
                let mut look = self.look(gpu, &object, part);
                look.mesh = meshes.len() as u32 - 1;
                parts.push((look, object.instance(part, part.bounds, view.lights)));
            }
        }

        parts.sort_by_key(|(look, _)| *look);
        let mut bytes = ByteBuf::with_capacity(parts.len() * INSTANCE_SIZE);
        let mut batches: Vec<Batch> = Vec::new();
        for (i, (look, (values, lights))) in parts.iter().enumerate() {
            let end = i as u32 + 1;
            match batches.last_mut().filter(|b| b.look == *look) {
                Some(batch) => batch.instances.end = end,
                None => batches.push(Batch {
                    look: *look,
                    instances: i as u32..end,
                }),
            }
            bytes.push_f32_array(*values);
            lights.iter().for_each(|&bits| bytes.push_u32(bits));
        }
        if self.instances.size() < bytes.len() as u64 {
            let size = (bytes.len() as u64).next_power_of_two();
            self.instances = make_instances(&gpu.device, size);
        }
        if !bytes.is_empty() {
            gpu.queue.write_buffer(&self.instances, 0, bytes.as_bytes());
        }
        self.skins.upload(gpu);
        MeshDraws {
            meshes,
            batches,
            culled,
        }
    }

    /// How a part is drawn, in the picture alone and as fine as it is.
    fn look(&mut self, gpu: &GpuContext, object: &Object, part: &GpuPart) -> Look {
        let material = &part.material;
        let texture = object.texture.or(part.texture.as_ref());
        let is_cutout = material.cutoff.is_some()
            || part.has_alpha
            || object.color.a * material.color[3] <= 0.0
            || texture.is_some_and(|t| t.has_alpha);
        let sides = if material.double_sided {
            DOUBLE_SIDED
        } else {
            0
        };
        Look {
            pipe: sides
                | if is_cutout { CUTOUT } else { 0 }
                | if object.joints.is_some() { SKINNED } else { 0 },
            binding: self.binding(gpu, texture, material.sampler),
            mesh: 0,
            part: 0,
            level: 0,
            shown: Shown::Picture,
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
        self.run(pass, draws, &self.pipes, Shown::Shadow);
    }

    pub fn draw_shadows(&self, pass: &mut wgpu::RenderPass<'_>, draws: &MeshDraws) {
        self.run(pass, draws, &self.shadow_pipes, Shown::Picture);
    }

    fn run(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        draws: &MeshDraws,
        pipes: &[wgpu::RenderPipeline; 8],
        without: Shown,
    ) {
        let mut now: Option<Look> = None;
        pass.set_vertex_buffer(1, self.instances.slice(..));
        for (look, instances) in draws.calls(without) {
            let mesh = draws.meshes[look.mesh as usize];
            if now.is_none_or(|now| now.pipe != look.pipe) {
                pass.set_pipeline(&pipes[look.pipe as usize]);
            }
            let is_skinned = |look: Look| look.pipe & SKINNED != 0;
            let was_skinned = now.is_some_and(is_skinned);
            if is_skinned(look)
                && let Some(vertices) = &mesh.skinned
            {
                if !was_skinned {
                    pass.set_bind_group(2, &self.skins.group, &[]);
                }
                if !was_skinned || now.is_none_or(|now| now.mesh != look.mesh) {
                    pass.set_vertex_buffer(2, vertices.buffer.slice(..));
                }
            }
            if now.is_none_or(|now| now.binding != look.binding) {
                pass.set_bind_group(1, &self.bindings[look.binding as usize].1, &[]);
            }
            if now.is_none_or(|now| now.mesh != look.mesh) {
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            }
            now = Some(look);
            pass.draw_indexed(draws.indices(&look), 0, instances);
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
