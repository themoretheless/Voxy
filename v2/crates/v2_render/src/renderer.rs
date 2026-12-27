use crate::mesh::{GpuMesh, build_frames};
use crate::{GpuContext, MeshPool, load_shader_source};
use std::collections::{BTreeMap, HashMap};
use std::time::Instant;
use v2_ecs::{DirectionalLight, MeshRenderer, TransformComponent, World};
use v2_math::{ByteBuf, Color, DVec3, Mat4, Quat, Vec2, Vec3, Vec4};
use v2_ui::{UiDrawList, UiTexture, build_font_atlas_rgba};
use v2_world::{ChunkPos, VoxelWorld, mesh_chunk};
use wgpu::util::DeviceExt;

const SHADOW_SIZE: u32 = 2048;
const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[derive(Clone, Copy, Debug)]
pub struct RenderCamera {
    pub position: DVec3,
    pub rotation: Quat,
    pub fov_deg: f32,
    pub near: f32,
    pub far: f32,
}

/// Edges of a box, drawn over the scene by tools.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub center: DVec3,
    pub rotation: Quat,
    pub half: Vec3,
    pub color: Color,
}

impl Default for RenderCamera {
    fn default() -> Self {
        Self {
            position: DVec3::new(0.0, 12.0, 22.0),
            rotation: Quat::from_euler_yxz(0.0, -0.35, 0.0),
            fov_deg: 60.0,
            near: 0.1,
            far: 400.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub cpu_render_ms: f32,
    pub mesh_draws: u32,
    pub voxel_chunks: u32,
    pub voxel_quads: u32,
    pub ui_batches: u32,
}

struct GpuChunk {
    epoch: u64,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    quad_count: u32,
    origin_buffer: wgpu::Buffer,
    origin_bind_group: wgpu::BindGroup,
}

struct MeshDrawSlot {
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

/// Unified Forward+ PBR renderer shared by Editor, Standalone Player, and Headless Capture.
pub struct WorldRenderer {
    uniform_bgl: wgpu::BindGroupLayout,
    tonemap_bgl: wgpu::BindGroupLayout,
    ui_params_bgl: wgpu::BindGroupLayout,
    ui_tex_bgl: wgpu::BindGroupLayout,

    frame_buffer: wgpu::Buffer,
    frame_bg: wgpu::BindGroup,
    shadow_frame_bg: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    _shadow_tex: wgpu::Texture,
    _shadow_sampler: wgpu::Sampler,

    hdr_size: (u32, u32),
    _hdr_tex: wgpu::Texture,
    hdr_view: wgpu::TextureView,
    _depth_tex: wgpu::Texture,
    depth_view: wgpu::TextureView,
    tonemap_bg: wgpu::BindGroup,
    hdr_sampler: wgpu::Sampler,

    shadow_mesh_pipe: wgpu::RenderPipeline,
    shadow_voxel_pipe: wgpu::RenderPipeline,
    sky_pipe: wgpu::RenderPipeline,
    mesh_pbr_pipe: wgpu::RenderPipeline,
    voxel_pbr_pipe: wgpu::RenderPipeline,
    tonemap_pipes: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    ui_pipes: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,

    ui_params_buf: wgpu::Buffer,
    ui_params_bg: wgpu::BindGroup,
    ui_sampler: wgpu::Sampler,
    _white_tex: wgpu::Texture,
    white_bg: wgpu::BindGroup,
    _font_tex: wgpu::Texture,
    font_bg: wgpu::BindGroup,
    cached_viewport_bg: Option<(usize, wgpu::BindGroup)>,

    gpu_chunks: BTreeMap<ChunkPos, GpuChunk>,
    mesh_slots: Vec<MeshDrawSlot>,
    /// Outlines of the last picture, those of one colour in one mesh.
    frames: Vec<(Vec<Outline>, GpuMesh)>,
}

impl std::fmt::Debug for WorldRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorldRenderer")
            .field("hdr_size", &self.hdr_size)
            .field("gpu_chunks", &self.gpu_chunks.len())
            .field("mesh_slots", &self.mesh_slots.len())
            .finish()
    }
}

impl WorldRenderer {
    pub fn new(gpu: &GpuContext) -> Result<Self, String> {
        let device = &gpu.device;

        let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });

        let shadow_frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow_frame_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let uniform_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("obj_uniform_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let tonemap_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tonemap_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let ui_params_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui_params_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let ui_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui_tex_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        // Shadow map (2048x2048 Depth32Float).
        let shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow_map"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow_sampler"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame_globals"),
            size: 320,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame_bg"),
            layout: &frame_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });

        let shadow_frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow_frame_bg"),
            layout: &shadow_frame_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buffer.as_entire_binding(),
            }],
        });

        let hdr_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (hdr_tex, hdr_view, depth_tex, depth_view, tonemap_bg) =
            create_hdr_targets(device, &tonemap_bgl, &hdr_sampler, 1280, 720);

        // Compile all core shaders through our `#include` preprocessor.
        let sh_shadow_mesh = compile_wgsl(device, "shadow_mesh.wgsl")?;
        let sh_shadow_voxel = compile_wgsl(device, "shadow_voxel.wgsl")?;
        let sh_sky = compile_wgsl(device, "sky.wgsl")?;
        let sh_mesh = compile_wgsl(device, "mesh_pbr.wgsl")?;
        let sh_voxel = compile_wgsl(device, "voxel_pbr.wgsl")?;

        let shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow_layout"),
            bind_group_layouts: &[Some(&shadow_frame_bgl), Some(&uniform_bgl)],
            immediate_size: 0,
        });
        let scene_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene_layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&uniform_bgl)],
            immediate_size: 0,
        });
        let sky_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky_layout"),
            bind_group_layouts: &[Some(&frame_bgl)],
            immediate_size: 0,
        });

        let mesh_pos_only = [Some(wgpu::VertexBufferLayout {
            array_stride: 24,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            }],
        })];
        let voxel_pos_only = [Some(wgpu::VertexBufferLayout {
            array_stride: 60,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            }],
        })];
        let mesh_full_layout = [Some(wgpu::VertexBufferLayout {
            array_stride: 24,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 12,
                    shader_location: 1,
                },
            ],
        })];
        let voxel_full_layout = [Some(wgpu::VertexBufferLayout {
            array_stride: 60,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 12,
                    shader_location: 1,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 24,
                    shader_location: 2,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 36,
                    shader_location: 3,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 48,
                    shader_location: 4,
                },
            ],
        })];

        let shadow_mesh_pipe =
            make_shadow_pipeline(device, &shadow_layout, &sh_shadow_mesh, &mesh_pos_only);
        let shadow_voxel_pipe =
            make_shadow_pipeline(device, &shadow_layout, &sh_shadow_voxel, &voxel_pos_only);

        let sky_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky_pipe"),
            layout: Some(&sky_layout),
            vertex: wgpu::VertexState {
                module: &sh_sky,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sh_sky,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let mesh_pbr_pipe = make_pbr_pipeline(device, &scene_layout, &sh_mesh, &mesh_full_layout);
        let voxel_pbr_pipe =
            make_pbr_pipeline(device, &scene_layout, &sh_voxel, &voxel_full_layout);

        // UI resources + persistent font atlas (uploaded ONCE!).
        let ui_params_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui_params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui_params_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui_params_bg"),
            layout: &ui_params_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ui_params_buf.as_entire_binding(),
            }],
        });
        let ui_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let white_tex = upload_rgba_texture(gpu, "ui_white", 1, 1, &[255, 255, 255, 255]);
        let white_view = white_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let white_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui_white_bg"),
            layout: &ui_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&white_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&ui_sampler),
                },
            ],
        });

        let (aw, ah, atlas_rgba) = build_font_atlas_rgba();
        let font_tex = upload_rgba_texture(gpu, "ui_font_atlas", aw, ah, &atlas_rgba);
        let font_view = font_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let font_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui_font_bg"),
            layout: &ui_tex_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&font_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&ui_sampler),
                },
            ],
        });

        Ok(Self {
            uniform_bgl,
            tonemap_bgl,
            ui_params_bgl,
            ui_tex_bgl,
            frame_buffer,
            frame_bg,
            shadow_frame_bg,
            shadow_view,
            _shadow_tex: shadow_tex,
            _shadow_sampler: shadow_sampler,
            hdr_size: (1280, 720),
            _hdr_tex: hdr_tex,
            hdr_view,
            _depth_tex: depth_tex,
            depth_view,
            tonemap_bg,
            hdr_sampler,
            shadow_mesh_pipe,
            shadow_voxel_pipe,
            sky_pipe,
            mesh_pbr_pipe,
            voxel_pbr_pipe,
            tonemap_pipes: HashMap::new(),
            ui_pipes: HashMap::new(),
            ui_params_buf,
            ui_params_bg,
            ui_sampler,
            _white_tex: white_tex,
            white_bg,
            _font_tex: font_tex,
            font_bg,
            cached_viewport_bg: None,
            gpu_chunks: BTreeMap::new(),
            mesh_slots: Vec::new(),
            frames: Vec::new(),
        })
    }

    fn ensure_hdr_size(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.hdr_size == (w, h) {
            return;
        }
        let (ht, hv, dt, dv, tb) =
            create_hdr_targets(device, &self.tonemap_bgl, &self.hdr_sampler, w, h);
        self._hdr_tex = ht;
        self.hdr_view = hv;
        self._depth_tex = dt;
        self.depth_view = dv;
        self.tonemap_bg = tb;
        self.hdr_size = (w, h);
    }

    fn ensure_tonemap_pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.tonemap_pipes.contains_key(&format) {
            return;
        }
        let shader = compile_wgsl(device, "tonemap.wgsl").expect("tonemap.wgsl valid");
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tonemap_layout"),
            bind_group_layouts: &[Some(&self.tonemap_bgl)],
            immediate_size: 0,
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tonemap_pipe"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_tonemap"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.tonemap_pipes.insert(format, pipe);
    }

    fn ensure_ui_pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.ui_pipes.contains_key(&format) {
            return;
        }
        let shader = compile_wgsl(device, "ui.wgsl").expect("ui.wgsl valid");
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui_layout"),
            bind_group_layouts: &[Some(&self.ui_params_bgl), Some(&self.ui_tex_bgl)],
            immediate_size: 0,
        });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui_pipe"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_ui"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: 32,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 8,
                            shader_location: 1,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 16,
                            shader_location: 2,
                        },
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_ui"),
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
        self.ui_pipes.insert(format, pipe);
    }

    fn sync_voxel_chunks(&mut self, gpu: &GpuContext, voxels: &VoxelWorld, cam_origin: DVec3) {
        let positions: Vec<ChunkPos> = voxels.chunk_positions().collect();
        for pos in positions {
            let Some(chunk) = voxels.chunk(pos) else {
                continue;
            };
            let needs_remesh = match self.gpu_chunks.get(&pos) {
                Some(gc) => gc.epoch != chunk.epoch,
                None => true,
            };
            if needs_remesh {
                let Some(mesh) = mesh_chunk(voxels, pos) else {
                    continue;
                };
                if mesh.is_empty() {
                    self.gpu_chunks.remove(&pos);
                    continue;
                }
                let mut vb = ByteBuf::with_capacity(mesh.vertices.len() * 60);
                for v in &mesh.vertices {
                    vb.push_f32_array(v.pos);
                    vb.push_f32_array(v.normal);
                    vb.push_f32_array(v.color);
                    vb.push_f32_array(v.pbr_ao);
                    vb.push_f32_array(v.emissive);
                }
                let mut ib = ByteBuf::with_capacity(mesh.indices.len() * 4);
                for &idx in &mesh.indices {
                    ib.push_u32(idx);
                }
                let vertex_buffer =
                    gpu.device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("voxel_vb"),
                            contents: vb.as_bytes(),
                            usage: wgpu::BufferUsages::VERTEX,
                        });
                let index_buffer =
                    gpu.device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("voxel_ib"),
                            contents: ib.as_bytes(),
                            usage: wgpu::BufferUsages::INDEX,
                        });
                let origin_buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("voxel_origin"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let origin_bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("voxel_origin_bg"),
                    layout: &self.uniform_bgl,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: origin_buffer.as_entire_binding(),
                    }],
                });
                self.gpu_chunks.insert(
                    pos,
                    GpuChunk {
                        epoch: mesh.epoch,
                        vertex_buffer,
                        index_buffer,
                        index_count: mesh.indices.len() as u32,
                        quad_count: mesh.quad_count() as u32,
                        origin_buffer,
                        origin_bind_group,
                    },
                );
            }
        }

        // Update camera-relative chunk origin uniforms (f64 subtraction before f32!).
        for (&pos, gc) in &self.gpu_chunks {
            let world_orig = pos.origin_world().as_dvec3();
            let rel = (world_orig - cam_origin).as_vec3();
            let mut buf = ByteBuf::with_capacity(16);
            buf.push_vec4(rel.extend(0.0));
            gpu.queue.write_buffer(&gc.origin_buffer, 0, buf.as_bytes());
        }
    }

    fn ensure_mesh_slots(&mut self, device: &wgpu::Device, needed: usize) {
        while self.mesh_slots.len() < needed {
            let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mesh_uniform"),
                size: 112,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mesh_bg"),
                layout: &self.uniform_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                }],
            });
            self.mesh_slots.push(MeshDrawSlot {
                uniform_buffer,
                bind_group,
            });
        }
    }

    /// Every zone of a level has an outline, so they are built again only when something changes.
    fn sync_frames(&mut self, gpu: &GpuContext, outlines: &[Outline]) {
        let mut groups: Vec<Vec<Outline>> = Vec::new();
        for &outline in outlines {
            match groups.iter_mut().find(|g| g[0].color == outline.color) {
                Some(group) => group.push(outline),
                None => groups.push(vec![outline]),
            }
        }
        let mut old = std::mem::take(&mut self.frames);
        for group in groups {
            let same = old.iter().position(|(outlines, _)| *outlines == group);
            let mesh = same.map(|i| old.swap_remove(i).1).unwrap_or_else(|| {
                let (vertices, indices) = build_frames(&group);
                GpuMesh::new(gpu, &vertices, &indices)
            });
            self.frames.push((group, mesh));
        }
    }

    /// Runs the unified 3-pass Forward+ PBR RenderGraph:
    /// `ShadowPass (3D + Voxels) -> SkyAndOpaquePbrPass (3D + Voxels) -> TonemapPass`.
    #[allow(clippy::too_many_arguments)]
    pub fn render_scene(
        &mut self,
        gpu: &GpuContext,
        meshes: &MeshPool,
        world: &World,
        voxels: &VoxelWorld,
        target_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        target_format: wgpu::TextureFormat,
        camera_override: Option<RenderCamera>,
        outlines: &[Outline],
    ) -> FrameStats {
        let started = Instant::now();
        let w = width.max(1);
        let h = height.max(1);
        self.ensure_hdr_size(&gpu.device, w, h);
        self.ensure_tonemap_pipeline(&gpu.device, target_format);

        // Select active camera from World or editor override.
        let cam = camera_override.unwrap_or_else(|| find_active_camera(world));
        let fwd = cam.rotation.rotate_vec3(Vec3::NEG_Z);
        let up = cam.rotation.rotate_vec3(Vec3::Y);
        let view = Mat4::look_at_rh(Vec3::ZERO, fwd, up);
        let proj = Mat4::perspective_rh_z01(
            cam.fov_deg.to_radians(),
            w as f32 / h as f32,
            cam.near,
            cam.far,
        );
        let view_proj = proj * view;
        let inv_view_proj = view_proj.inverse();

        // Pick directional sun light.
        let sun = world
            .iter::<DirectionalLight>()
            .next()
            .map(|(_, &l)| l)
            .unwrap_or_default();
        let sun_dir = sun.direction.normalize_or_zero();

        // Center directional shadow frustum on scene origin relative to camera.
        let shadow_center_rel = (DVec3::new(0.0, 5.0, -2.0) - cam.position).as_vec3();
        let light_eye = shadow_center_rel + sun_dir * 55.0;
        let light_view = Mat4::look_at_rh(light_eye, shadow_center_rel, Vec3::Y);
        let light_proj = Mat4::orthographic_rh_z01(-34.0, 34.0, -34.0, 34.0, 1.0, 120.0);
        let light_view_proj = light_proj * light_view;

        let mut frame_buf = ByteBuf::with_capacity(320);
        frame_buf.push_mat4(view_proj);
        frame_buf.push_mat4(inv_view_proj);
        frame_buf.push_mat4(light_view_proj);
        frame_buf.push_vec4(sun_dir.extend(0.0));
        frame_buf.push_vec4(Vec4::new(
            sun.color.r,
            sun.color.g,
            sun.color.b,
            sun.intensity,
        ));
        frame_buf.push_color(Color::rgb(0.05, 0.16, 0.52)); // sky zenith (linear)
        frame_buf.push_color(Color::rgb(0.28, 0.48, 0.78)); // sky horizon (linear)
        frame_buf.push_color(Color::rgb(0.09, 0.12, 0.08)); // ground bounce (linear)
        frame_buf.push_color(Color::rgb(0.28, 0.46, 0.72)); // fog color (linear)
        frame_buf.push_vec4(Vec4::new(0.0042, 1.0, w as f32, h as f32));
        gpu.queue
            .write_buffer(&self.frame_buffer, 0, frame_buf.as_bytes());

        // Sync voxel chunks incrementally by epoch.
        self.sync_voxel_chunks(gpu, voxels, cam.position);

        // Prepare per-mesh uniform uploads.
        self.sync_frames(gpu, outlines);
        let frames = std::mem::take(&mut self.frames);
        let mut draw_list: Vec<(&GpuMesh, bool, Mat4, Color, Vec3, f32, f32)> = Vec::new();
        for (entity, mr) in world.iter::<MeshRenderer>() {
            let tr = world.get::<TransformComponent>(entity);
            let (Some(tr), Some(mesh)) = (tr, meshes.get(&mr.mesh)) else {
                continue;
            };
            let model = tr.to_transform().to_camera_relative_mat4(cam.position);
            draw_list.push((
                mesh,
                mr.cast_shadows,
                model,
                mr.base_color,
                mr.emissive,
                mr.roughness,
                mr.metallic,
            ));
        }

        // Crisp frames for tools, rendered through the exact same PBR pipeline.
        for (outlines, mesh) in &frames {
            let (center, color) = (outlines[0].center, outlines[0].color);
            let model = Mat4::from_translation((center - cam.position).as_vec3());
            let glow = Vec3::new(color.r, color.g, color.b) * 4.5;
            draw_list.push((mesh, false, model, color, glow, 0.2, 0.0));
        }

        self.ensure_mesh_slots(&gpu.device, draw_list.len());
        for (i, (_, _, model, color, emissive, roughness, metallic)) in draw_list.iter().enumerate()
        {
            let mut ub = ByteBuf::with_capacity(112);
            ub.push_mat4(*model);
            ub.push_color(*color);
            ub.push_vec4(emissive.extend(0.0));
            ub.push_vec4(Vec4::new(*roughness, *metallic, 0.0, 0.0));
            gpu.queue
                .write_buffer(&self.mesh_slots[i].uniform_buffer, 0, ub.as_bytes());
        }

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("v2_frame_encoder"),
            });

        // Pass 1: ShadowMap (3D meshes + Voxel chunks share ONE shadow map!).
        if sun.cast_shadows {
            let mut sp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow_pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            sp.set_bind_group(0, &self.shadow_frame_bg, &[]);
            sp.set_pipeline(&self.shadow_mesh_pipe);
            for (i, (m, cast, ..)) in draw_list.iter().enumerate() {
                if !cast {
                    continue;
                }
                sp.set_bind_group(1, &self.mesh_slots[i].bind_group, &[]);
                sp.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                sp.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                sp.draw_indexed(0..m.index_count, 0, 0..1);
            }
            sp.set_pipeline(&self.shadow_voxel_pipe);
            for gc in self.gpu_chunks.values() {
                sp.set_bind_group(1, &gc.origin_bind_group, &[]);
                sp.set_vertex_buffer(0, gc.vertex_buffer.slice(..));
                sp.set_index_buffer(gc.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                sp.draw_indexed(0..gc.index_count, 0, 0..1);
            }
        }

        // Pass 2: Sky + Opaque PBR (3D meshes + Voxel chunks share ONE HDR lighting pass!).
        let mut voxel_quads = 0u32;
        {
            let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pbr_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            rp.set_bind_group(0, &self.frame_bg, &[]);
            rp.set_pipeline(&self.sky_pipe);
            rp.draw(0..3, 0..1);

            rp.set_pipeline(&self.mesh_pbr_pipe);
            for (i, (m, ..)) in draw_list.iter().enumerate() {
                rp.set_bind_group(1, &self.mesh_slots[i].bind_group, &[]);
                rp.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                rp.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                rp.draw_indexed(0..m.index_count, 0, 0..1);
            }

            rp.set_pipeline(&self.voxel_pbr_pipe);
            for gc in self.gpu_chunks.values() {
                rp.set_bind_group(1, &gc.origin_bind_group, &[]);
                rp.set_vertex_buffer(0, gc.vertex_buffer.slice(..));
                rp.set_index_buffer(gc.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                rp.draw_indexed(0..gc.index_count, 0, 0..1);
                voxel_quads += gc.quad_count;
            }
        }

        // Pass 3: Tonemap HDR -> target_view.
        {
            let pipe = self.tonemap_pipes.get(&target_format).unwrap();
            let mut tp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("tonemap_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            tp.set_pipeline(pipe);
            tp.set_bind_group(0, &self.tonemap_bg, &[]);
            tp.draw(0..3, 0..1);
        }

        gpu.queue.submit(Some(encoder.finish()));

        let mesh_draws = draw_list.len() as u32;
        self.frames = frames;
        FrameStats {
            cpu_render_ms: started.elapsed().as_secs_f32() * 1000.0,
            mesh_draws,
            voxel_chunks: self.gpu_chunks.len() as u32,
            voxel_quads,
            ui_batches: 0,
        }
    }

    /// Renders a `UiDrawList` (HUD or full Editor shell) using the persistent font atlas.
    #[allow(clippy::too_many_arguments)]
    pub fn render_ui(
        &mut self,
        gpu: &GpuContext,
        target_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        target_format: wgpu::TextureFormat,
        draw_list: &UiDrawList,
        viewport_view: Option<(usize, &wgpu::TextureView)>,
        clear: Option<wgpu::Color>,
    ) {
        if draw_list.indices.is_empty() && clear.is_none() {
            return;
        }
        let w = width.max(1);
        let h = height.max(1);
        self.ensure_ui_pipeline(&gpu.device, target_format);

        let mut pbuf = ByteBuf::with_capacity(16);
        pbuf.push_vec2(Vec2::new(w as f32, h as f32));
        pbuf.push_vec2(Vec2::ZERO);
        gpu.queue
            .write_buffer(&self.ui_params_buf, 0, pbuf.as_bytes());

        if let Some((key, view)) = viewport_view {
            let needs_bg = self
                .cached_viewport_bg
                .as_ref()
                .is_none_or(|(k, _)| *k != key);
            if needs_bg {
                let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ui_viewport_bg"),
                    layout: &self.ui_tex_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.ui_sampler),
                        },
                    ],
                });
                self.cached_viewport_bg = Some((key, bg));
            }
        }

        let vb_bytes = if !draw_list.vertices.is_empty() {
            let mut vb = ByteBuf::with_capacity(draw_list.vertices.len() * 32);
            for v in &draw_list.vertices {
                vb.push_f32_array(v.pos);
                vb.push_f32_array(v.uv);
                vb.push_f32_array(v.color);
            }
            Some(vb)
        } else {
            None
        };
        let ib_bytes = if !draw_list.indices.is_empty() {
            let mut ib = ByteBuf::with_capacity(draw_list.indices.len() * 4);
            for &idx in &draw_list.indices {
                ib.push_u32(idx);
            }
            Some(ib)
        } else {
            None
        };

        let vb_gpu = vb_bytes.as_ref().map(|vb| {
            gpu.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("ui_vb"),
                    contents: vb.as_bytes(),
                    usage: wgpu::BufferUsages::VERTEX,
                })
        });
        let ib_gpu = ib_bytes.as_ref().map(|ib| {
            gpu.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("ui_ib"),
                    contents: ib.as_bytes(),
                    usage: wgpu::BufferUsages::INDEX,
                })
        });

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("v2_ui_encoder"),
            });
        {
            let pipe = self.ui_pipes.get(&target_format).unwrap();
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: match clear {
                            Some(c) => wgpu::LoadOp::Clear(c),
                            None => wgpu::LoadOp::Load,
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &self.ui_params_bg, &[]);
            if let (Some(vb), Some(ib)) = (&vb_gpu, &ib_gpu) {
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                for batch in &draw_list.batches {
                    let x = batch.clip_rect[0].min(w);
                    let y = batch.clip_rect[1].min(h);
                    let cw = batch.clip_rect[2].min(w.saturating_sub(x));
                    let ch = batch.clip_rect[3].min(h.saturating_sub(y));
                    if cw == 0 || ch == 0 {
                        continue;
                    }
                    let bg = match batch.texture {
                        UiTexture::White => &self.white_bg,
                        UiTexture::FontAtlas => &self.font_bg,
                        UiTexture::Viewport => self
                            .cached_viewport_bg
                            .as_ref()
                            .map(|(_, bg)| bg)
                            .unwrap_or(&self.white_bg),
                    };
                    pass.set_scissor_rect(x, y, cw, ch);
                    pass.set_bind_group(1, bg, &[]);
                    pass.draw_indexed(
                        batch.index_start..batch.index_start + batch.index_count,
                        0,
                        0..1,
                    );
                }
            }
        }
        gpu.queue.submit(Some(encoder.finish()));
    }
}

pub fn read_texture_rgba(
    gpu: &GpuContext,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let bytes_per_pixel = 4u32;
    let unpadded_bpr = width * bytes_per_pixel;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bpr = unpadded_bpr.div_ceil(align) * align;

    let staging = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback_staging"),
        size: (padded_bpr * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("readback_encoder"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bpr),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    gpu.queue.submit(Some(encoder.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("GPU poll failed: {e}"))?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("map_async failed: {e}"))?;

    let mapped = slice
        .get_mapped_range()
        .map_err(|e| format!("get_mapped_range failed: {e}"))?;
    let mut rgba = Vec::with_capacity((unpadded_bpr * height) as usize);
    for y in 0..height as usize {
        let start = y * padded_bpr as usize;
        rgba.extend_from_slice(&mapped[start..start + unpadded_bpr as usize]);
    }
    drop(mapped);
    staging.unmap();
    Ok(rgba)
}

fn find_active_camera(world: &World) -> RenderCamera {
    for (entity, cam) in world.iter::<v2_ecs::Camera3D>() {
        if cam.active
            && let Some(tr) = world.get::<TransformComponent>(entity)
        {
            return RenderCamera {
                position: tr.position,
                rotation: tr.rotation,
                fov_deg: cam.fov_deg,
                near: cam.near,
                far: cam.far,
            };
        }
    }
    RenderCamera::default()
}

fn compile_wgsl(device: &wgpu::Device, name: &str) -> Result<wgpu::ShaderModule, String> {
    let src = load_shader_source(name)?;
    Ok(device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    }))
}

fn create_hdr_targets(
    device: &wgpu::Device,
    tonemap_bgl: &wgpu::BindGroupLayout,
    hdr_sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
) -> (
    wgpu::Texture,
    wgpu::TextureView,
    wgpu::Texture,
    wgpu::TextureView,
    wgpu::BindGroup,
) {
    let hdr_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hdr_color"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let hdr_view = hdr_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene_depth"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());
    let tonemap_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("tonemap_bg"),
        layout: tonemap_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&hdr_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(hdr_sampler),
            },
        ],
    });
    (hdr_tex, hdr_view, depth_tex, depth_view, tonemap_bg)
}

fn make_shadow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow_pipe"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 2.0,
                clamp: 0.0,
            },
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

fn make_pbr_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("pbr_pipe"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR_FORMAT,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn upload_rgba_texture(
    gpu: &GpuContext,
    label: &str,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> wgpu::Texture {
    let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    tex
}
