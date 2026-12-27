use crate::chunks::ChunkPass;
use crate::decals::DecalPass;
use crate::fog::FogPass;
use crate::lights::{Lights, make_light_buffer};
use crate::mesh::{GpuMesh, build_frames};
use crate::mesh_pass::{MeshPass, View};
use crate::sprites::SpritePass;
use crate::{GpuContext, MeshPool, load_shader_source};
use std::collections::HashMap;
use std::time::Instant;
use v2_ecs::{Atmosphere, DirectionalLight, Inactive, TransformComponent, World};
use v2_math::{ByteBuf, Color, DVec3, Frustum, Mat4, Quat, Vec2, Vec3, Vec4};
use v2_ui::text::GlyphAtlas;
use v2_ui::{UiDrawList, UiTexture, build_font_atlas_rgba};
use v2_world::{ChunkMesh, VoxelWorld};
use wgpu::util::DeviceExt;

const SHADOW_SIZE: u32 = 2048;
pub(crate) const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[derive(Clone, Copy, Debug)]
pub struct RenderCamera {
    pub position: DVec3,
    pub rotation: Quat,
    pub fov_deg: f32,
    /// Metres from bottom to top of a picture without perspective, otherwise 0.
    pub ortho_height: f32,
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
            ortho_height: 0.0,
            near: 0.1,
            far: 400.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub cpu_render_ms: f32,
    pub mesh_draws: u32,
    /// Triangles of meshes in the picture.
    pub triangles: u32,
    /// Parts of meshes outside of the picture.
    pub culled: u32,
    /// Point and spot lights that shine, and how many more there was no room for.
    pub lights: u32,
    pub lights_dropped: u32,
    pub decals: u32,
    pub sprite_draws: u32,
    /// Chunks with something to see, wherever the camera looks.
    pub voxel_chunks: u32,
    pub voxel_draws: u32,
    pub voxel_quads: u32,
    /// Chunks that this picture had to wait for.
    pub voxel_meshed: u32,
    pub ui_batches: u32,
}

/// What tools may want to see differently.
#[derive(Clone, Copy, Debug)]
pub struct RenderOptions {
    /// Leaves out what is not in the picture.
    pub cull: bool,
    /// Draws distant meshes with fewer triangles.
    pub lod: bool,
    /// Shows the marks that zones would leave.
    pub templates: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            cull: true,
            lod: true,
            templates: false,
        }
    }
}

/// Unified Forward+ PBR renderer shared by Editor, Standalone Player, and Headless Capture.
pub struct WorldRenderer {
    pub options: RenderOptions,
    tonemap_bgl: wgpu::BindGroupLayout,
    ui_params_bgl: wgpu::BindGroupLayout,
    ui_tex_bgl: wgpu::BindGroupLayout,

    frame_buffer: wgpu::Buffer,
    light_buffer: wgpu::Buffer,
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

    sky_pipe: wgpu::RenderPipeline,
    mesh_pass: MeshPass,
    chunk_pass: ChunkPass,
    sprite_pass: SpritePass,
    decal_pass: DecalPass,
    fog_pass: FogPass,
    tonemap_pipes: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    /// For pictures and for glyphs.
    ui_pipes: HashMap<wgpu::TextureFormat, [wgpu::RenderPipeline; 2]>,

    ui_params_buf: wgpu::Buffer,
    ui_params_bg: wgpu::BindGroup,
    ui_sampler: wgpu::Sampler,
    _white_tex: wgpu::Texture,
    white_bg: wgpu::BindGroup,
    _font_tex: wgpu::Texture,
    font_bg: wgpu::BindGroup,
    cached_viewport_bg: Option<(usize, wgpu::BindGroup)>,
    /// Coverage of the glyphs, as large as the atlas that it was made of.
    glyphs: Option<(wgpu::Texture, wgpu::BindGroup)>,

    /// Outlines of the last picture, those of one colour in one mesh.
    frames: Vec<(Vec<Outline>, GpuMesh)>,
}

impl std::fmt::Debug for WorldRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorldRenderer")
            .field("hdr_size", &self.hdr_size)
            .field("chunks", &self.chunk_pass.count())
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
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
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
        let light_buffer = make_light_buffer(device);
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
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: light_buffer.as_entire_binding(),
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
        let sh_sky = compile_wgsl(device, "sky.wgsl")?;

        let sky_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky_layout"),
            bind_group_layouts: &[Some(&frame_bgl)],
            immediate_size: 0,
        });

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

        let mesh_pass = MeshPass::new(gpu, &frame_bgl, &shadow_frame_bgl)?;
        let chunk_pass = ChunkPass::new(gpu, &frame_bgl, &shadow_frame_bgl)?;
        let sprite_pass = SpritePass::new(gpu, &frame_bgl)?;
        let decal_pass = DecalPass::new(gpu, &frame_bgl, &mesh_pass.layout, &mesh_pass.white)?;
        let fog_pass = FogPass::new(gpu, &frame_bgl)?;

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
            options: RenderOptions::default(),
            tonemap_bgl,
            ui_params_bgl,
            ui_tex_bgl,
            frame_buffer,
            light_buffer,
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
            sky_pipe,
            mesh_pass,
            chunk_pass,
            sprite_pass,
            decal_pass,
            fog_pass,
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
            glyphs: None,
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
        self.fog_pass.forget_depth();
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
        let pipe = |entry_point: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
                    entry_point: Some(entry_point),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        let pipes = [pipe("fs_ui"), pipe("fs_glyph")];
        self.ui_pipes.insert(format, pipes);
    }

    /// Forgets the terrain drawn so far. Has to be called when another `VoxelWorld` takes its
    /// place, because the chunks of both may have the same epochs.
    pub fn forget_voxels(&mut self) {
        self.chunk_pass.clear();
    }

    /// Uploads a chunk of a world that is about to take the place of the one that is drawn.
    pub fn upload_ahead(&mut self, gpu: &GpuContext, level: u8, mesh: &ChunkMesh) {
        self.chunk_pass.upload_ahead(gpu, level, mesh);
    }

    /// That world will not come, or another one instead of it.
    pub fn forget_ahead(&mut self) {
        self.chunk_pass.forget_ahead();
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

    /// Runs the unified Forward+ PBR RenderGraph:
    /// `ShadowPass (3D + Voxels) -> SkyAndOpaquePbrPass (3D + Voxels, decals) -> FogPass (if there
    /// is some) -> TonemapPass -> SpritePass`.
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
        let (aspect, near, far) = (w as f32 / h as f32, cam.near, cam.far);
        let proj = if cam.ortho_height > 0.0 {
            let y = cam.ortho_height * 0.5;
            Mat4::orthographic_rh_z01(-y * aspect, y * aspect, -y, y, near, far)
        } else {
            Mat4::perspective_rh_z01(cam.fov_deg.to_radians(), aspect, near, far)
        };
        let view_proj = proj * view;
        let inv_view_proj = view_proj.inverse();

        // Pick directional sun light.
        let mut suns = world.iter::<DirectionalLight>();
        let authored = suns.find(|(e, _)| !world.has::<Inactive>(*e));
        let sun = authored.map(|(_, &l)| l).unwrap_or_default();
        let sun_dir = sun.direction.normalize_or_zero();
        let ahead = voxels.window().map(|_| fwd);
        let light_view_proj = sun_view(&sun, sun_dir, cam.position, ahead);

        let mut air = world.iter::<Atmosphere>();
        let air = air.find(|(e, _)| !world.has::<Inactive>(*e));
        let air = air.map(|(_, &a)| a).unwrap_or_default();

        let mut frame_buf = ByteBuf::with_capacity(320);
        frame_buf.push_mat4(view_proj);
        frame_buf.push_mat4(inv_view_proj);
        frame_buf.push_mat4(light_view_proj);
        frame_buf.push_vec4(sun_dir.extend(0.04 / 68.0 * sun.shadow_size));
        frame_buf.push_vec4(Vec4::new(
            sun.color.r,
            sun.color.g,
            sun.color.b,
            sun.intensity,
        ));
        let is_flat = cam.ortho_height > 0.0;
        let ground = Color {
            a: if is_flat { 1.0 } else { 0.0 },
            ..air.ground
        };
        for color in [air.sky_zenith, air.sky_horizon, ground, air.fog_color] {
            frame_buf.push_color(color);
        }
        // Without a light in the scene fog only takes light away.
        let scatters = if authored.is_some() { 1.0 } else { 0.0 };
        frame_buf.push_vec4(Vec4::new(air.fog_density, scatters, w as f32, h as f32));
        gpu.queue
            .write_buffer(&self.frame_buffer, 0, frame_buf.as_bytes());

        let frustum = Frustum::new(&view_proj);
        let lights = Lights::gather(world, &cam, &frustum);
        gpu.queue
            .write_buffer(&self.light_buffer, 0, lights.bytes().as_bytes());

        // Sync voxel chunks incrementally by epoch.
        self.chunk_pass.sync(gpu, voxels);

        // Crisp frames for tools are drawn through the exact same PBR pipeline.
        self.sync_frames(gpu, outlines);
        let frames = self.frames.iter().map(|(outlines, mesh)| {
            let (center, color) = (outlines[0].center, outlines[0].color);
            let place = Mat4::from_translation((center - cam.position).as_vec3());
            (mesh, place, color)
        });
        let from = View {
            position: cam.position,
            forward: fwd,
            near: cam.near,
            pixels: match is_flat {
                true => h as f32 / cam.ortho_height,
                false => h as f32 * 0.5 / (cam.fov_deg.to_radians() * 0.5).tan(),
            },
            is_flat,
            camera: frustum,
            sun: sun.cast_shadows.then(|| Frustum::new(&light_view_proj)),
            lights: &lights,
            options: self.options,
        };
        let draws = self.mesh_pass.prepare(gpu, meshes, world, &from, frames);
        let templates = self.options.templates;
        let pass = &mut self.decal_pass;
        let decals = pass.prepare(gpu, meshes, world, &cam, &frustum, templates);
        let size = [w, h];
        let pass = &mut self.fog_pass;
        let fogs = pass.prepare(gpu, world, &cam, &view_proj, size, &self.depth_view);

        let chunks = self.chunk_pass.collect(gpu, &from);

        let sprites = &mut self.sprite_pass;
        let sprite_draws = sprites.prepare(gpu, meshes, world, cam.position, &frustum);

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("v2_frame_encoder"),
            });

        // Pass 1: ShadowMap (3D meshes + Voxel chunks share ONE shadow map!).
        // A sun without shadows needs an empty map, not that of an earlier picture.
        {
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
            if sun.cast_shadows {
                sp.set_bind_group(0, &self.shadow_frame_bg, &[]);
                self.mesh_pass.draw_shadows(&mut sp, &draws);
                self.chunk_pass.draw_shadows(&mut sp, &chunks);
            }
        }

        // Pass 2: Sky + Opaque PBR (3D meshes + Voxel chunks share ONE HDR lighting pass!).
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

            self.mesh_pass.draw(&mut rp, &draws);

            self.chunk_pass.draw(&mut rp, &chunks);
            self.decal_pass.draw(&mut rp, &decals);
        }

        // Fog reads the depth of everything before it.
        if !fogs.is_empty() {
            let mut fp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fog_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            fp.set_bind_group(0, &self.frame_bg, &[]);
            self.fog_pass.draw(&mut fp, &fogs);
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

        // Pass 4: Sprites in their own colours, behind what is solid.
        let (frame, depth) = (&self.frame_bg, &self.depth_view);
        self.sprite_pass
            .draw(gpu, &mut encoder, frame, target_view, depth, target_format);

        gpu.queue.submit(Some(encoder.finish()));

        let (mesh_draws, triangles) = draws.count();
        FrameStats {
            cpu_render_ms: started.elapsed().as_secs_f32() * 1000.0,
            mesh_draws,
            triangles,
            culled: draws.culled,
            lights: lights.len() as u32,
            lights_dropped: lights.dropped,
            decals: decals.count,
            sprite_draws,
            voxel_chunks: self.chunk_pass.count(),
            voxel_draws: chunks.count(),
            voxel_quads: chunks.quads(),
            voxel_meshed: self.chunk_pass.meshed,
            ui_batches: 0,
        }
    }

    fn ui_texture(&self, gpu: &GpuContext, view: &wgpu::TextureView) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui_texture_bg"),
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
        })
    }

    /// Uploads what is new in the glyph atlas. Has to come before `render_ui` with a list that
    /// was drawn with it.
    pub fn upload_glyphs(&mut self, gpu: &GpuContext, atlas: &mut GlyphAtlas) {
        let side = atlas.size();
        if self.glyphs.as_ref().is_none_or(|(t, _)| t.width() != side) {
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("glyph_atlas"),
                size: wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = self.ui_texture(gpu, &view);
            self.glyphs = Some((texture, bg));
            atlas.mark_all();
        }
        let (Some((texture, _)), Some([x, y, right, bottom])) = (&self.glyphs, atlas.take_dirty())
        else {
            return;
        };
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            atlas.pixels(),
            wgpu::TexelCopyBufferLayout {
                offset: u64::from(y * side + x),
                bytes_per_row: Some(side),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: right - x,
                height: bottom - y,
                depth_or_array_layers: 1,
            },
        );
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
                let bg = self.ui_texture(gpu, view);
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
            let pipes = self.ui_pipes.get(&target_format).unwrap();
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
            pass.set_pipeline(&pipes[0]);
            pass.set_bind_group(0, &self.ui_params_bg, &[]);
            if let (Some(vb), Some(ib)) = (&vb_gpu, &ib_gpu) {
                pass.set_vertex_buffer(0, vb.slice(..));
                pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                let mut is_glyphs = false;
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
                        UiTexture::Glyphs => match &self.glyphs {
                            Some((_, bg)) => bg,
                            None => continue,
                        },
                        UiTexture::Viewport => self
                            .cached_viewport_bg
                            .as_ref()
                            .map(|(_, bg)| bg)
                            .unwrap_or(&self.white_bg),
                    };
                    if is_glyphs != (batch.texture == UiTexture::Glyphs) {
                        is_glyphs = !is_glyphs;
                        pass.set_pipeline(&pipes[is_glyphs as usize]);
                    }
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

/// Projection of the shadow map, relative to the camera. It goes along with the camera when the
/// light says so, and where terrain is loaded around the viewer.
fn sun_view(sun: &DirectionalLight, sun_dir: Vec3, camera: DVec3, ahead: Option<Vec3>) -> Mat4 {
    let up = match sun_dir.y.abs() < 0.999 {
        true => Vec3::Y,
        false => Vec3::Z,
    };
    let size = sun.shadow_size;
    let mut center = sun.shadow_center;
    if sun.shadow_follow || ahead.is_some() {
        // In steps of whole points of the map, or the edges of shadows would crawl.
        let step = (size / SHADOW_SIZE as f32) as f64;
        let side = (-sun_dir).cross(up).normalize_or_zero();
        center = camera + (ahead.unwrap_or_default() * (size * 0.3)).as_dvec3();
        let wanted = center;
        for axis in [side, side.cross(-sun_dir)].map(Vec3::as_dvec3) {
            let along = wanted.x * axis.x + wanted.y * axis.y + wanted.z * axis.z;
            center += axis * ((along / step).floor() * step - along);
        }
    }
    let center = (center - camera).as_vec3();
    // Deeper than wide, for the shadows of what is high above.
    let unit = size / 68.0;
    let view = Mat4::look_at_rh(center + sun_dir * (55.0 * unit), center, up);
    let half = size * 0.5;
    Mat4::orthographic_rh_z01(-half, half, -half, half, unit, 120.0 * unit) * view
}

/// The camera that a game is seen through.
pub fn find_active_camera(world: &World) -> RenderCamera {
    for (entity, cam) in world.iter::<v2_ecs::Camera3D>() {
        if cam.active
            && !world.has::<Inactive>(entity)
            && let Some(tr) = world.get::<TransformComponent>(entity)
        {
            return RenderCamera {
                position: tr.position,
                rotation: tr.rotation,
                fov_deg: cam.fov_deg,
                ortho_height: cam.ortho_height,
                near: cam.near,
                far: cam.far,
            };
        }
    }
    RenderCamera::default()
}

pub(crate) fn compile_wgsl(
    device: &wgpu::Device,
    name: &str,
) -> Result<wgpu::ShaderModule, String> {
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
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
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

/// `fragment` is needed only by what has holes.
pub(crate) fn make_shadow_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertex: &str,
    fragment: Option<&str>,
    cull_mode: Option<wgpu::Face>,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow_pipe"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            cull_mode,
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
        fragment: fragment.map(|entry| wgpu::FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(crate) fn make_pbr_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertex: &str,
    fragment: &str,
    cull_mode: Option<wgpu::Face>,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("pbr_pipe"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers,
        },
        primitive: wgpu::PrimitiveState {
            cull_mode,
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
            entry_point: Some(fragment),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the shadow map shows a place of the world, in points of the map, and how deep.
    fn on_map(sun: &DirectionalLight, camera: DVec3, place: DVec3) -> [f64; 3] {
        let view = sun_view(sun, sun.direction.normalize_or_zero(), camera, None);
        let p = view.transform_point((place - camera).as_vec3());
        let points = SHADOW_SIZE as f64 / 2.0;
        [p.x as f64 * points, p.y as f64 * points, p.z as f64]
    }

    #[test]
    fn a_following_shadow_map_moves_by_whole_points() {
        for direction in [
            Vec3::new(0.62, 0.68, 0.39),
            Vec3::Y,
            Vec3::new(1.0, 0.1, 0.0),
        ] {
            let sun = DirectionalLight {
                direction: direction.normalize(),
                shadow_follow: true,
                ..DirectionalLight::default()
            };
            let place = DVec3::new(30_000.3, 2.7, -500.1);
            let first = on_map(&sun, place, place);
            for i in 0..50 {
                let way = DVec3::new(0.013, 0.002, 0.017) * i as f64;
                let now = on_map(&sun, place + way, place);
                for axis in 0..2 {
                    let moved = now[axis] - first[axis];
                    let off = (moved - moved.round()).abs();
                    assert!(off < 0.02, "{off} points at step {i} of {direction:?}");
                    assert!(now[axis].abs() < 60.0, "not around the camera");
                }
            }
        }
    }

    #[test]
    fn the_shadow_map_reaches_as_far_as_it_says() {
        let sun = |shadow_size| DirectionalLight {
            direction: Vec3::X,
            shadow_size,
            shadow_center: DVec3::new(7.0, 8.0, 9.0),
            ..DirectionalLight::default()
        };
        for size in [10.0, 68.0, 500.0f32] {
            let at = |x: f32, y: f32| {
                let place = DVec3::new(7.0 + x as f64, 8.0 + y as f64, 9.0);
                on_map(&sun(size), DVec3::ZERO, place)
            };
            let edge = at(0.0, size * 0.499);
            assert!((edge[1].abs() - 0.998 * SHADOW_SIZE as f64 / 2.0).abs() < 0.5);
            let deep = [at(size * 0.75, 0.0)[2], at(size * -0.9, 0.0)[2]];
            assert!(deep[0] > 0.0 && deep[1] < 1.0, "{deep:?}");
        }
    }
}
