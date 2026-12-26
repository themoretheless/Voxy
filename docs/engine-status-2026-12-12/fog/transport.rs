//! Side by side comparison of the full-resolution fog compute pass.
//! Receives two shader directories. The input header, scene textures, camera,
//! grid and GPU are identical in a pair. Each run starts with five warm frames.
#[path = "../../../crates/voxy_render/src/surface/timing.rs"]
mod timing;

use glam::camera::rh::{proj::directx, view::look_at_mat4};
use glam::Vec3;
use std::path::Path;
use wgpu::{util::DeviceExt, *};

struct Fixture {
    name: &'static str,
    size: [u32; 2],
    shape: [u32; 3],
    light: [f32; 3],
    samples: u32,
    density: f32,
    depth: f32,
    inside: bool,
    orthographic: bool,
}
const RIVER: Fixture = Fixture {
    name: "river",
    size: [1920, 1080],
    shape: [1; 3],
    light: [-0.45, 0.84, 0.6],
    samples: 24,
    density: 0.08,
    depth: 0.9992,
    inside: false,
    orthographic: false,
};
const SMALL: Fixture = Fixture {
    size: [640, 360],
    ..RIVER
};

impl Fixture {
    fn words(&self) -> Vec<u32> {
        let [w, h] = self.size;
        let target = Vec3::new(0., 0.65, -0.55);
        let yaw = 0.31_f32;
        let pitch = 0.74_f32;
        let distance = if self.inside { 2. } else { 11.65 };
        let eye = target
            + Vec3::new(
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                yaw.cos() * pitch.cos(),
            ) * distance;
        let aspect = w as f32 / h as f32;
        let projection = if self.orthographic {
            directx::orthographic(-6. * aspect, 6. * aspect, -6., 6., 0.01, 30.)
        } else {
            directx::perspective(
                std::f32::consts::FRAC_PI_3,
                aspect,
                distance * 0.001,
                distance * 100.,
            )
        };
        let inverse = (projection * look_at_mat4(eye, target, Vec3::Y)).inverse();
        let cells = self.shape.iter().product::<u32>();
        let mut data = Vec::from(self.shape);
        data.extend([cells, w * h, u32::from(self.samples > 0)]);
        data.extend([-6.0_f32, 0., -6.].map(f32::to_bits));
        data.extend(
            (Vec3::new(12., 6., 12.) / Vec3::from_array(self.shape.map(|n| n as f32)))
                .to_array()
                .map(f32::to_bits),
        );
        for i in 0..cells {
            data.push((self.density * (1.0 + 0.1 * (i % 8) as f32)).to_bits());
        }
        data.extend(inverse.to_cols_array().map(f32::to_bits));
        data.extend(eye.to_array().map(f32::to_bits));
        data.extend([u32::from(self.orthographic), w, h]);
        if self.samples > 0 {
            data.extend(
                Vec3::from_array(self.light)
                    .normalize()
                    .to_array()
                    .map(f32::to_bits),
            );
            data.extend([1.11_f32, 1.11, 1.11, 0.75, 0.15].map(f32::to_bits));
            data.push(self.samples);
        }
        data
    }
}

fn prepare(device: &Device, dir: &Path, full: bool) -> ComputePipeline {
    let mut source = String::new();
    for name in [
        "medium_transport",
        "droplet_extinction_common",
        "droplet_extinction_scene",
        "scene_fog/optics",
        "scene_fog_output",
    ] {
        source.push_str(&std::fs::read_to_string(dir.join(format!("{name}.wgsl"))).unwrap());
        source.push('\n');
    }
    source = source.replace("storage, read_write", "storage, read");
    if full {
        source = source.replace("rgba16float", "rgba32float");
    }
    let shader = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("comparison fog shader"),
        source: ShaderSource::Wgsl(source.into()),
    });
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &shader,
        entry_point: Some("cs_main"),
        compilation_options: Default::default(),
        cache: None,
    })
}

struct Scene {
    color: Texture,
    depth: Texture,
    result: Texture,
    header: Buffer,
}
impl Scene {
    fn init(device: &Device, queue: &Queue, c: &Fixture, full: bool) -> Self {
        let [width, height] = c.size;
        let tex = |format, usage| {
            device.create_texture(&TextureDescriptor {
                label: None,
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let sample = TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
        let color = tex(TextureFormat::Rgba16Float, sample);
        let depth = tex(TextureFormat::Depth32Float, sample);
        let result = tex(
            if full {
                TextureFormat::Rgba32Float
            } else {
                TextureFormat::Rgba16Float
            },
            TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC,
        );
        let header = device.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            usage: BufferUsages::STORAGE,
            contents: bytemuck::cast_slice(&c.words()),
        });
        let mut enc = device.create_command_encoder(&Default::default());
        drop(enc.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &color.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color {
                        r: 0.73,
                        g: 0.4,
                        b: 0.1,
                        a: 1.,
                    }),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &depth.create_view(&Default::default()),
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(c.depth),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        }));
        queue.submit([enc.finish()]);
        Self {
            color,
            depth,
            result,
            header,
        }
    }
    fn measure(&self, d: &Device, q: &Queue, pipe: &ComputePipeline, runs: u32) -> Vec<f64> {
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.header.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(
                        &self.color.create_view(&Default::default()),
                    ),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(
                        &self.depth.create_view(&Default::default()),
                    ),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::TextureView(
                        &self.result.create_view(&Default::default()),
                    ),
                },
            ],
        });
        let stamps = timing::FrameTimestampBatch::new(d, q, runs).unwrap();
        for i in 0..runs + 5 {
            let mut enc = d.create_command_encoder(&Default::default());
            let stamp = i
                .checked_sub(5)
                .and_then(|frame| stamps.frame(frame))
                .and_then(|t| t.writes(true, true));
            {
                let mut pass = enc.begin_compute_pass(&ComputePassDescriptor {
                    label: None,
                    timestamp_writes: stamp.map(|t| ComputePassTimestampWrites {
                        query_set: t.query_set,
                        beginning_of_pass_write_index: t.beginning_of_pass_write_index,
                        end_of_pass_write_index: t.end_of_pass_write_index,
                    }),
                });
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(
                    self.color.width().div_ceil(8),
                    self.color.height().div_ceil(8),
                    1,
                );
            }
            q.submit([enc.finish()]);
        }
        stamps.read_ms().unwrap()
    }
    fn pixels(&self, d: &Device, q: &Queue, full: bool) -> Vec<u8> {
        let row = self.result.width() * if full { 16 } else { 8 };
        assert!(row.is_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT));
        let buf = d.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(row) * u64::from(self.result.height()),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = d.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.result.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buf,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            self.result.size(),
        );
        q.submit([enc.finish()]);
        let (send, recv) = std::sync::mpsc::sync_channel(1);
        buf.slice(..)
            .map_async(MapMode::Read, move |r| send.send(r).unwrap());
        d.poll(PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let pixels = buf.slice(..).get_mapped_range().unwrap().to_vec();
        buf.unmap();
        pixels
    }
}

fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let pairs: u32 = args[3].parse().unwrap();
    let frames: u32 = args[4].parse().unwrap();
    let full = args.get(5).is_some_and(|v| v == "rgba32");
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
        required_features: Features::TIMESTAMP_QUERY,
        ..Default::default()
    }))
    .unwrap();
    let info = adapter.get_info();
    eprintln!(
        "{} {:?} {:?} period {} ns",
        info.name,
        info.backend,
        info.device_type,
        queue.get_timestamp_period()
    );
    let pipes = [
        prepare(&device, Path::new(&args[1]), full),
        prepare(&device, Path::new(&args[2]), full),
    ];
    let mut cases = vec![
        RIVER,
        Fixture {
            name: "inside",
            inside: true,
            depth: 1.,
            ..SMALL
        },
        Fixture {
            name: "axial",
            light: [0., -1., 0.],
            depth: 1.,
            ..SMALL
        },
        Fixture {
            name: "grid",
            shape: [3, 2, 4],
            depth: 1.,
            ..SMALL
        },
        Fixture {
            name: "unlit",
            samples: 0,
            depth: 1.,
            ..SMALL
        },
    ];
    if full {
        for (name, n) in [("one", 1), ("odd", 7), ("limit", 128)] {
            cases.push(Fixture {
                name,
                samples: n,
                light: [1., 0., -1.],
                orthographic: true,
                depth: 0.8,
                ..SMALL
            });
        }
        cases.extend([
            Fixture {
                name: "dense",
                density: 450.,
                depth: 1.,
                inside: true,
                ..SMALL
            },
            Fixture {
                name: "thin",
                density: 1e-6,
                ..SMALL
            },
            Fixture {
                name: "empty",
                density: 0.,
                ..SMALL
            },
            Fixture {
                name: "near",
                depth: 0.,
                ..SMALL
            },
            Fixture {
                name: "many",
                shape: [16, 4, 4],
                light: [0., 0., 1.],
                ..SMALL
            },
        ]);
    }
    if args.get(6).is_some_and(|arg| arg == "--sweep") {
        cases.clear();
        for n in 1_u32..=128 {
            for i in 0..12 {
                let light = [
                    [0., 0., -1.],
                    [0., 0., 1.],
                    [0., 1., 0.],
                    [0., -1., 0.],
                    [1., 0., 0.],
                    [-1., 0., 0.],
                    [1.0e-10, 1., -1.0e-8],
                    [0.5, -1., 0.5],
                    [-1., -1., -1.],
                    [0.65, -0.27, 0.75],
                    [-0.45, 0.84, 0.6],
                    [(n as f32 * 2.61).sin(), -0.02, (n as f32 * 0.97).cos()],
                ][i];
                let j = i + n as usize;
                cases.push(Fixture {
                    name: "sweep",
                    size: [128, 72],
                    shape: [1; 3],
                    light,
                    samples: n,
                    density: [1.0e-7, 0.08, 0.01, 1.0, 9.0, 100.0][(j / 3) % 6],
                    depth: [0.9992, 0.9998, 1., 0.9979, 0.996][(j * 5 + i + n as usize / 5) % 5],
                    inside: j % 3 == 0,
                    orthographic: j % 2 == 0,
                });
            }
        }
    }
    for (index, case) in cases.into_iter().enumerate() {
        let scene = Scene::init(&device, &queue, &case, full);
        let mut reference: Option<Vec<u8>> = None;
        for pair in 1..=pairs {
            for variant in if pair % 2 == 1 { [0, 1] } else { [1, 0] } {
                let times = scene.measure(&device, &queue, &pipes[variant], frames);
                let pixels = scene.pixels(&device, &queue, full);
                let hash = blake3::hash(&pixels).to_hex();
                if let Some(old) = &reference {
                    let stride = if full { 16 } else { 8 };
                    let diff = pixels
                        .chunks_exact(stride)
                        .zip(old.chunks_exact(stride))
                        .filter(|(a, b)| a != b)
                        .count();
                    assert_eq!(
                        diff, 0,
                        "{} index {} pair {} variant {} different pixels",
                        case.name, index, pair, variant
                    );
                } else {
                    reference = Some(pixels);
                }
                println!("{} {} {} {} {:?}", case.name, pair, variant, hash, times);
            }
        }
    }
}
