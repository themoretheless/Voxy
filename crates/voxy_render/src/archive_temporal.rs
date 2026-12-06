//! Temporal AA for immutable polygon meshes, including camera reprojection and sky.
use crate::{ComputeError, ComputeMemoryBudget};
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ArchiveAntialiasing {
    Off,
    #[default]
    Spatial,
    Temporal,
    /// Native MetalFX temporal AA at the scene's full render resolution.
    MetalFx,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Frame {
    inverse_vp: [[f32; 4]; 4],
    previous_vp: [[f32; 4]; 4],
    current_vp: [[f32; 4]; 4],
    eye: [f32; 4],
    jitter: [f32; 4],
    settings: [f32; 4],
    // aperture diameter m, focus distance m, focal length m, motion blur shutter fraction
    lens: [f32; 4],
    // sensor width m, max circle of confusion px, unused, unused
    sensor: [f32; 4],
}
/// Physical thin-lens camera for depth of field and shutter motion blur.
/// All zero disables both effects.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArchiveCameraLens {
    pub focal_length_m: f32,
    pub f_number: f32,
    pub focus_distance_m: f32,
    /// Fraction of the frame interval the shutter is open (0.5 = 180 degrees).
    pub shutter_fraction: f32,
    pub sensor_width_m: f32,
}
#[derive(Debug)]
struct DisplayBindSet {
    frame: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    color: [wgpu::BindGroup; 2],
}

#[derive(Debug)]
pub(crate) struct ArchiveTemporal {
    #[cfg(target_os = "macos")]
    metalfx: Option<crate::metalfx::MetalFxTemporal>,
    pub current: Arc<voxy_gpu_core::ManagedTexture>,
    color: [Arc<voxy_gpu_core::ManagedTexture>; 2],
    _depths: [Arc<voxy_gpu_core::ManagedTexture>; 2],
    motion: Arc<voxy_gpu_core::ManagedTexture>,
    expected: Arc<voxy_gpu_core::ManagedTexture>,
    motion_view: wgpu::TextureView,
    expected_view: wgpu::TextureView,
    color_views: [wgpu::TextureView; 2],
    uniform: crate::ComputeStorage,
    guides: wgpu::RenderPipeline,
    guide_bind: wgpu::BindGroup,
    resolve: wgpu::ComputePipeline,
    frame_bind: wgpu::BindGroup,
    resolve_binds: [wgpu::BindGroup; 2],
    display: wgpu::RenderPipeline,
    display_linear: wgpu::RenderPipeline,
    display_binds: [DisplayBindSet; 2],
    linear_output: bool,
    previous: Mat4,
    previous_eye: Vec3,
    previous_direction: Vec3,
    previous_jitter: Vec2,
    read: usize,
    frames: u32,
    reset: bool,
    native: bool,
    pub lens: ArchiveCameraLens,
    bloom: crate::bloom::Bloom,
}

fn view_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    views: &[&wgpu::TextureView],
    uniform: Option<&wgpu::Buffer>,
) -> wgpu::BindGroup {
    let mut entries: Vec<_> = views
        .iter()
        .enumerate()
        .map(|(i, v)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: wgpu::BindingResource::TextureView(v),
        })
        .collect();
    if let Some(uniform) = uniform {
        entries.push(wgpu::BindGroupEntry {
            binding: 1,
            resource: uniform.as_entire_binding(),
        });
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("polygon temporal bindings"),
        layout,
        entries: &entries,
    })
}

fn build_display_bind_set(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    uniform: &wgpu::Buffer,
    color_views: &[wgpu::TextureView; 2],
    shared_views: [&wgpu::TextureView; 3],
    bloom_sampler: &wgpu::Sampler,
) -> DisplayBindSet {
    let [expected, motion, bloom] = shared_views;
    let frame = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("polygon temporal display settings"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 1,
            resource: uniform.as_entire_binding(),
        }],
    });
    let empty = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(1),
        entries: &[],
    });
    let layout2 = pipeline.get_bind_group_layout(2);
    let make_color = |color: &wgpu::TextureView| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("polygon temporal display color"),
            layout: &layout2,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(color),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(expected),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(motion),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(bloom),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(bloom_sampler),
                },
            ],
        })
    };
    let color = [make_color(&color_views[0]), make_color(&color_views[1])];
    DisplayBindSet {
        frame,
        empty,
        color,
    }
}
fn texture(
    device: &wgpu::Device,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
) -> Result<Arc<voxy_gpu_core::ManagedTexture>, ComputeError> {
    ComputeMemoryBudget::for_device(device).allocate_texture(&wgpu::TextureDescriptor {
        label: Some("polygon temporal AA"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST
            | if format == wgpu::TextureFormat::Rg16Float {
                wgpu::TextureUsages::empty()
            } else {
                wgpu::TextureUsages::STORAGE_BINDING
            },
        view_formats: &[],
    })
}
impl ArchiveTemporal {
    pub(crate) fn diagnostic_views(&self) -> Vec<(&'static str, wgpu::TextureView)> {
        vec![
            (
                "scene-before-taa",
                self.current.create_view(&Default::default()),
            ),
            (
                "taa-current",
                self.color[self.read].create_view(&Default::default()),
            ),
            (
                "taa-previous",
                self.color[1 - self.read].create_view(&Default::default()),
            ),
            ("motion", self.motion.create_view(&Default::default())),
            (
                "expected-depth",
                self.expected.create_view(&Default::default()),
            ),
            ("temporal-bloom", self.bloom.output()),
        ]
    }
    pub(crate) fn diagnostic_uniform(&self) -> &wgpu::Buffer {
        &self.uniform
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn new(
        device: &wgpu::Device,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
        mode: ArchiveAntialiasing,
        depth_view: &wgpu::TextureView,
    ) -> Result<Self, ComputeError> {
        #[cfg(target_os = "macos")]
        let metalfx = if mode == ArchiveAntialiasing::MetalFx {
            Some(crate::metalfx::MetalFxTemporal::new(device, w, h)?)
        } else {
            None
        };
        #[cfg(not(target_os = "macos"))]
        if mode == ArchiveAntialiasing::MetalFx {
            return Err(ComputeError::Unsupported);
        }
        let expanded = voxy_gpu_core::resolve_wgsl_includes(
            include_str!("archive_temporal.wgsl"),
            &[(
                "display_transform.wgsl",
                include_str!("display_transform.wgsl"),
            )],
        )?;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("polygon TAA"),
            source: wgpu::ShaderSource::Wgsl(expanded),
        });
        let render = |entry: &str, targets: &[Option<wgpu::ColorTargetState>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets,
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let target = |format| {
            Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })
        };
        let guides = render(
            "fs_guides",
            &[
                target(wgpu::TextureFormat::Rg16Float),
                target(wgpu::TextureFormat::R32Float),
            ],
        );
        let display = render("fs_display", &[target(format)]);
        let display_linear = render("fs_display", &[target(wgpu::TextureFormat::Rgba16Float)]);
        let resolve = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("polygon TAA resolve"),
            layout: None,
            module: &shader,
            entry_point: Some("cs_resolve"),
            compilation_options: Default::default(),
            cache: None,
        });
        let [uniform] = ComputeMemoryBudget::for_device(device).allocate_buffers([
            voxy_gpu_core::ManagedBufferDescriptor {
                label: "polygon TAA matrices",
                size: std::mem::size_of::<Frame>() as u64,
                contents: None,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            },
        ])?;
        let current = texture(device, w, h, wgpu::TextureFormat::Rgba16Float)?;
        let color = [
            texture(device, w, h, wgpu::TextureFormat::Rgba16Float)?,
            texture(device, w, h, wgpu::TextureFormat::Rgba16Float)?,
        ];
        let depths = [
            texture(device, w, h, wgpu::TextureFormat::R32Float)?,
            texture(device, w, h, wgpu::TextureFormat::R32Float)?,
        ];
        let motion = texture(device, w, h, wgpu::TextureFormat::Rg16Float)?;
        let expected = texture(device, w, h, wgpu::TextureFormat::R32Float)?;
        let bloom = crate::bloom::Bloom::new(device, w, h)?;
        let current_view = current.create_view(&Default::default());
        let color_views = [
            color[0].create_view(&Default::default()),
            color[1].create_view(&Default::default()),
        ];
        let depth_views = [
            depths[0].create_view(&Default::default()),
            depths[1].create_view(&Default::default()),
        ];
        let motion_view = motion.create_view(&Default::default());
        let expected_view = expected.create_view(&Default::default());
        let bloom_view = bloom.output();
        let guide_bind = view_bind_group(
            device,
            &guides.get_bind_group_layout(0),
            &[depth_view],
            Some(&uniform),
        );
        let frame_bind = view_bind_group(
            device,
            &resolve.get_bind_group_layout(0),
            &[depth_view],
            Some(&uniform),
        );
        let resolve_layout1 = resolve.get_bind_group_layout(1);
        let resolve_binds = [0usize, 1].map(|read| {
            let write = 1 - read;
            view_bind_group(
                device,
                &resolve_layout1,
                &[
                    &current_view,
                    &color_views[read],
                    &depth_views[read],
                    &motion_view,
                    &expected_view,
                    &color_views[write],
                    &depth_views[write],
                ],
                None,
            )
        });
        let display_binds = [
            build_display_bind_set(
                device,
                &display,
                &uniform,
                &color_views,
                [&expected_view, &motion_view, &bloom_view],
                bloom.sampler(),
            ),
            build_display_bind_set(
                device,
                &display_linear,
                &uniform,
                &color_views,
                [&expected_view, &motion_view, &bloom_view],
                bloom.sampler(),
            ),
        ];
        Ok(Self {
            current,
            color,
            _depths: depths,
            motion,
            expected,
            motion_view,
            expected_view,
            color_views,
            uniform,
            guides,
            guide_bind,
            resolve,
            frame_bind,
            resolve_binds,
            display,
            display_linear,
            display_binds,
            linear_output: false,
            previous: Mat4::IDENTITY,
            previous_eye: Vec3::ZERO,
            previous_direction: Vec3::NEG_Z,
            previous_jitter: Vec2::ZERO,
            read: 0,
            frames: 0,
            reset: true,
            native: mode == ArchiveAntialiasing::MetalFx,
            lens: ArchiveCameraLens::default(),
            bloom,
            #[cfg(target_os = "macos")]
            metalfx,
        })
    }
    pub fn motion_texture(&self) -> &wgpu::Texture {
        &self.motion
    }
    pub fn reset(&mut self) {
        self.reset = true;
        self.frames = 0;
    }
    pub fn jitter(&self) -> Vec2 {
        halton_jitter(self.frames)
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        vp: Mat4,
        jittered: Mat4,
        eye: Vec3,
        direction: Vec3,
        display_mode: f32,
        headroom: f32,
    ) {
        self.linear_output = display_mode > 2.5;
        self.reset |= eye.distance(self.previous_eye) > 2.
            || direction.normalize().dot(self.previous_direction) < 0.5;
        let static_camera = !self.reset && vp == self.previous;
        let jitter =
            self.jitter() / Vec2::new(self.current.width() as f32, self.current.height() as f32);
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&Frame {
                inverse_vp: jittered.inverse().to_cols_array_2d(),
                previous_vp: if self.reset { vp } else { self.previous }.to_cols_array_2d(),
                current_vp: vp.to_cols_array_2d(),
                eye: [eye.x, eye.y, eye.z, f32::from(static_camera)],
                jitter: [
                    jitter.x,
                    jitter.y,
                    self.previous_jitter.x,
                    self.previous_jitter.y,
                ],
                settings: [
                    f32::from(self.reset),
                    if self.native { 0. } else { 0.9 },
                    display_mode,
                    headroom,
                ],
                lens: [
                    if self.lens.f_number > 0. {
                        self.lens.focal_length_m / self.lens.f_number
                    } else {
                        0.
                    },
                    self.lens.focus_distance_m,
                    self.lens.focal_length_m,
                    self.lens.shutter_fraction,
                ],
                sensor: [self.lens.sensor_width_m, 24., 0., 0.],
            }),
        );
        self.previous = vp;
        self.previous_eye = eye;
        self.previous_direction = direction.normalize();
        self.previous_jitter = jitter;
    }
    pub fn encode_guides(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let attachment = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("polygon camera motion and depth"),
                color_attachments: &[
                    attachment(&self.motion_view),
                    attachment(&self.expected_view),
                ],
                ..Default::default()
            });
            pass.set_pipeline(&self.guides);
            pass.set_bind_group(0, &self.guide_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        // In software TAA mode run `cs_resolve`; in native MetalFX mode bind the
        // resources in an empty 0-workgroup pass so wgpu tracks lifetime/usage
        // without running redundant software TAA before `encodeToCommandBuffer`.
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("polygon temporal resolve"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.resolve);
            pass.set_bind_group(0, &self.frame_bind, &[]);
            pass.set_bind_group(1, &self.resolve_binds[self.read], &[]);
            if !self.native {
                pass.dispatch_workgroups(
                    self.current.width().div_ceil(8),
                    self.current.height().div_ceil(8),
                    1,
                );
            }
        }
    }
    #[cfg(target_os = "macos")]
    pub fn native(&self) -> bool {
        self.native
    }
    #[cfg(target_os = "macos")]
    pub fn encode_native(&mut self, encoder: &mut wgpu::CommandEncoder, depth: &wgpu::Texture) {
        let jitter = self.jitter();
        if let Some(metalfx) = &mut self.metalfx {
            metalfx.encode(
                encoder,
                &self.current,
                depth,
                &self.motion,
                &self.color[1 - self.read],
                jitter,
                self.reset,
            );
        }
    }
    pub fn encode_display(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let (pipeline, binds) = if self.linear_output {
            (&self.display_linear, &self.display_binds[1])
        } else {
            (&self.display, &self.display_binds[0])
        };
        let write = 1 - self.read;
        self.bloom.encode(device, encoder, &self.color_views[write]);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("polygon temporal HDR display"),
                timestamp_writes,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &binds.frame, &[]);
            pass.set_bind_group(1, &binds.empty, &[]);
            pass.set_bind_group(2, &binds.color[write], &[]);
            pass.draw(0..3, 0..1);
        }
        self.read = write;
        self.reset = false;
        self.frames = self.frames.wrapping_add(1);
    }
}
pub fn halton_jitter(frame: u32) -> Vec2 {
    fn halton(mut i: u32, base: u32) -> f32 {
        let mut f = 1.;
        let mut r = 0.;
        while i > 0 {
            f /= base as f32;
            r += f * (i % base) as f32;
            i /= base;
        }
        r
    }
    let i = frame % 8 + 1;
    Vec2::new(halton(i, 2) - 0.5, halton(i, 3) - 0.5)
}

/// Converts linear RGB into YCoCg color space `[Y, Co, Cg]` for Temporal AA neighborhood clamping.
#[must_use]
pub fn rgb_to_ycocg(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb;
    [
        0.25 * r + 0.5 * g + 0.25 * b,
        0.5 * r - 0.5 * b,
        -0.25 * r + 0.5 * g - 0.25 * b,
    ]
}

/// Converts YCoCg `[Y, Co, Cg]` back into linear RGB.
#[must_use]
pub fn ycocg_to_rgb(ycocg: [f32; 3]) -> [f32; 3] {
    let [y, co, cg] = ycocg;
    let tmp = y - cg;
    [tmp + co, y + cg, tmp - co]
}

/// Computes Jimenez (2016) 5-tap bicubic Catmull-Rom filter weights and bilinear tap UV offsets
/// (omitting the 4 corner taps of the 4x4 grid) for sharp temporal history resampling.
#[must_use]
pub fn catmull_rom_5tap_weights(frac_uv: [f32; 2]) -> ([f32; 5], [[f32; 2]; 5]) {
    let f = [
        if frac_uv[0].is_finite() {
            frac_uv[0].clamp(0.0, 1.0)
        } else {
            0.5
        },
        if frac_uv[1].is_finite() {
            frac_uv[1].clamp(0.0, 1.0)
        } else {
            0.5
        },
    ];
    let cr_1d = |t: f32| -> [f32; 4] {
        let t2 = t * t;
        let t3 = t2 * t;
        [
            -0.5 * t + t2 - 0.5 * t3,
            1.0 - 2.5 * t2 + 1.5 * t3,
            0.5 * t + 2.0 * t2 - 1.5 * t3,
            -0.5 * t2 + 0.5 * t3,
        ]
    };
    let wx = cr_1d(f[0]);
    let wy = cr_1d(f[1]);
    let w12_x = (wx[1] + wx[2]).max(1e-6);
    let w12_y = (wy[1] + wy[2]).max(1e-6);
    let off12_x = wx[2] / w12_x - f[0];
    let off12_y = wy[2] / w12_y - f[1];
    let off0_x = -1.0 - f[0];
    let off3_x = 2.0 - f[0];
    let off0_y = -1.0 - f[1];
    let off3_y = 2.0 - f[1];

    let raw_weights = [
        w12_x * wy[0],
        wx[0] * w12_y,
        w12_x * w12_y,
        wx[3] * w12_y,
        w12_x * wy[3],
    ];
    let sum: f32 = raw_weights.iter().sum();
    let inv_sum = if sum.abs() > 1e-6 { 1.0 / sum } else { 1.0 };
    let weights = raw_weights.map(|w| w * inv_sum);
    let offsets = [
        [off12_x, off0_y],
        [off0_x, off12_y],
        [off12_x, off12_y],
        [off3_x, off12_y],
        [off12_x, off3_y],
    ];
    (weights, offsets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_pod_layout_matches_wgsl_struct_definition() {
        let expanded = voxy_gpu_core::resolve_wgsl_includes(
            include_str!("archive_temporal.wgsl"),
            &[(
                "display_transform.wgsl",
                include_str!("display_transform.wgsl"),
            )],
        )
        .expect("display_transform include resolves");
        let module = naga::front::wgsl::parse_str(&expanded).expect("valid archive_temporal.wgsl");
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        );
        validator.validate(&module).expect("naga validation passes");
        let (_, frame_ty) = module
            .types
            .iter()
            .find(|(_, ty)| ty.name.as_deref() == Some("Frame"))
            .expect("Frame struct exists in archive_temporal.wgsl");
        let naga::TypeInner::Struct { members, span } = &frame_ty.inner else {
            panic!("expected WGSL struct");
        };
        assert_eq!(*span as usize, std::mem::size_of::<Frame>());
        assert_eq!(
            members[0].offset as usize,
            std::mem::offset_of!(Frame, inverse_vp)
        );
        assert_eq!(
            members[1].offset as usize,
            std::mem::offset_of!(Frame, previous_vp)
        );
        assert_eq!(
            members[2].offset as usize,
            std::mem::offset_of!(Frame, current_vp)
        );
        assert_eq!(members[3].offset as usize, std::mem::offset_of!(Frame, eye));
        assert_eq!(
            members[4].offset as usize,
            std::mem::offset_of!(Frame, jitter)
        );
        assert_eq!(
            members[5].offset as usize,
            std::mem::offset_of!(Frame, settings)
        );
        assert_eq!(
            members[6].offset as usize,
            std::mem::offset_of!(Frame, lens)
        );
        assert_eq!(
            members[7].offset as usize,
            std::mem::offset_of!(Frame, sensor)
        );
    }

    #[test]
    fn ycocg_round_trips_linear_rgb() {
        let rgb = [0.8_f32, 0.35, 0.15];
        let back = ycocg_to_rgb(rgb_to_ycocg(rgb));
        for i in 0..3 {
            assert!((rgb[i] - back[i]).abs() < 1e-6);
        }
        let (weights, _) = catmull_rom_5tap_weights([0.35, 0.65]);
        let sum: f32 = weights.iter().sum();
        assert!((sum - 1.0).abs() < 1e-6);
        assert!(weights[2] > 0.5);
    }
}
