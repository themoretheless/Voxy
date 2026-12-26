//! Offscreen Metal photoreal bodycam scenarios: far/near handoff, wet/dry, far LOD,
//! render-scale upscale, near-PBR LOD, quality presets (high/balanced/performance) and
//! near-shader offscreen cost. Kept out of `far_lod.rs` to respect the 1500-line budget.

#[cfg(target_os = "macos")]
use std::sync::Arc;
#[cfg(target_os = "macos")]
use std::time::Instant;

#[cfg(target_os = "macos")]
use voxy_core::f16_to_f32;

#[cfg(target_os = "macos")]
use super::super::camera_math::perspective_camera_view_projection;
#[cfg(target_os = "macos")]
use super::super::*;
#[cfg(target_os = "macos")]
use super::far_mesh;

#[cfg(target_os = "macos")]
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "offscreen Metal photoreal bodycam scenario at 64x64 and 1920x1080; keeps HDR readback and handoff assertions together"
)]
fn metal_offscreen_bodycam_photoreal_pass_draws_far_and_near_occludes_handoff() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::METAL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let photoreal_camera_layout = create_photoreal_camera_layout(&device);
    let material_layout = create_material_layout(&device);
    let skin_layout = create_skin_layout(&device);
    let (photoreal_pipeline, _, _, _) = create_photoreal_pipelines(
        &device,
        wgpu::TextureFormat::Rgba16Float,
        &photoreal_camera_layout,
        &material_layout,
        &skin_layout,
    );
    let far_pipeline = pipelines::create_far_photoreal_pipelines(
        &device,
        wgpu::TextureFormat::Rgba16Float,
        &photoreal_camera_layout,
        &material_layout,
    );
    let camera = CameraView {
        eye: Vec3::new(16.0, 70.0, 90.0),
        target: Vec3::new(16.0, 10.0, 16.0),
        ..CameraView::default()
    };
    let rig = BodycamRig::default();
    let chunk_meta = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("far photoreal metal metadata"),
        contents: bytemuck::bytes_of(&ChunkMeta::zeroed()),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let light_words = vec![0_u32; voxy_core::CHUNK_VOLUME / 4];
    let light_data = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("far photoreal metal light"),
        contents: bytemuck::cast_slice(&light_words),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let pack = MaterialPack::new(
        1,
        1,
        vec![
            MaterialLayer {
                rgba8_srgb: Arc::from([255_u8, 255, 255, 255]),
            },
            MaterialLayer {
                rgba8_srgb: Arc::from([80_u8, 80, 80, 255]),
            },
        ],
    )
    .unwrap();
    let materials = MaterialSet::upload(&device, &queue, &pack);
    let material_bind = create_material_bind_group(&device, &material_layout, &materials);

    let pos = MacroChunkPos::new(1, 0, 0, 0).unwrap();
    let far_mesh = far_mesh(0);
    let prepared =
        PreparedFarLod::try_pack(&[(pos, &far_mesh)], ChunkPos { x: 0, y: 0, z: 0 }).unwrap();
    let far_quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("far photoreal metal quads"),
        contents: bytemuck::cast_slice(&prepared.quads),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let near_quad = GpuQuad {
        origin: [0, 8, 0, 0],
        extent_face: [32, 32, 3, 0],
        material_layer: [1, 0],
        ao_diagonal: [3; 4],
        chunk_slot: [0, 0],
    };
    let near_quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("far photoreal metal near quad"),
        contents: bytemuck::bytes_of(&near_quad),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let close = |a: (f32, f32, f32), b: (f32, f32, f32)| {
        (a.0 - b.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4 && (a.2 - b.2).abs() < 1e-4
    };
    let luma = |p: (f32, f32, f32)| p.0 + p.1 + p.2;
    for (width, height) in [(64_u32, 64_u32), (1920, 1080)] {
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal metal camera"),
            contents: bytemuck::bytes_of(&photoreal_camera_uniform(
                width,
                height,
                camera,
                &rig,
                Vec3::new(16.0, 20.0, 30.0),
                Vec3::new(0.0, -20.0, -14.0).normalize(),
                0.65,
            )),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let camera_bind = create_camera_bind_group(
            &device,
            &photoreal_camera_layout,
            &camera_buffer,
            &chunk_meta,
            &light_data,
        );
        // Dry variant (wetness 0, same flashlight) exercises the wet-clearcoat /
        // puddle / porous-darkening path against the wet far render.
        let dry_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal metal dry camera"),
            contents: bytemuck::bytes_of(&photoreal_camera_uniform(
                width,
                height,
                camera,
                &rig,
                Vec3::new(16.0, 20.0, 30.0),
                Vec3::new(0.0, -20.0, -14.0).normalize(),
                0.0,
            )),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let dry_camera_bind = create_camera_bind_group(
            &device,
            &photoreal_camera_layout,
            &dry_camera_buffer,
            &chunk_meta,
            &light_data,
        );
        // Opt-in fast far-detail LOD (`--far-photoreal-fast`): viewport.z = 1.
        let mut fast_uniform = photoreal_camera_uniform(
            width,
            height,
            camera,
            &rig,
            Vec3::new(16.0, 20.0, 30.0),
            Vec3::new(0.0, -20.0, -14.0).normalize(),
            0.65,
        );
        fast_uniform.viewport[2] = 1.0;
        let fast_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal metal fast camera"),
            contents: bytemuck::bytes_of(&fast_uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let fast_camera_bind = create_camera_bind_group(
            &device,
            &photoreal_camera_layout,
            &fast_camera_buffer,
            &chunk_meta,
            &light_data,
        );
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("far photoreal metal hdr color"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color_view = color.create_view(&Default::default());
        let (_depth, depth_view) = create_depth(&device, width, height);
        let row_bytes: u32 = width * 8;
        let view_projection = perspective_camera_view_projection(width, height, camera);
        let render = |draw_far: bool, draw_near: bool, camera_bind: &wgpu::BindGroup| -> Vec<u8> {
            let staging = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("far photoreal metal readback"),
                size: u64::from(row_bytes) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("far photoreal metal pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &color_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                if draw_far {
                    pipelines::encode_far_layers(
                        &mut pass,
                        &far_pipeline,
                        camera_bind,
                        &material_bind,
                        &far_quads,
                        &prepared.draws,
                        view_projection,
                        camera.eye,
                        false,
                    );
                }
                if draw_near {
                    pass.set_pipeline(&photoreal_pipeline.opaque);
                    pass.set_bind_group(0, camera_bind, &[]);
                    pass.set_bind_group(1, &material_bind, &[]);
                    pass.set_vertex_buffer(0, near_quads.slice(..));
                    pass.draw(0..6, 0..1);
                }
            }
            encoder.copy_texture_to_buffer(
                color.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &staging,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row_bytes),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            let submission = queue.submit([encoder.finish()]);
            let (tx, rx) = std::sync::mpsc::channel();
            staging
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: Some(submission),
                    timeout: None,
                })
                .unwrap();
            rx.recv().unwrap().unwrap();
            let mapped = staging.slice(..).get_mapped_range().unwrap();
            let pixels = mapped.to_vec();
            drop(mapped);
            staging.unmap();
            pixels
        };
        let pixel = |pixels: &[u8], x: usize, y: usize| -> (f32, f32, f32) {
            let offset = y * row_bytes as usize + x * 8;
            let channel = |i: usize| {
                f16_to_f32(u16::from_le_bytes([
                    pixels[offset + i * 2],
                    pixels[offset + i * 2 + 1],
                ]))
            };
            (channel(0), channel(1), channel(2))
        };
        let far_only = render(true, false, &camera_bind);
        let near_only = render(false, true, &camera_bind);
        let both = render(true, true, &camera_bind);
        let mut far_lit = 0;
        let mut near_lit = 0;
        let mut both_far = 0;
        let mut both_near = 0;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let far_pixel = pixel(&far_only, x, y);
                let near_pixel = pixel(&near_only, x, y);
                let both_pixel = pixel(&both, x, y);
                if luma(far_pixel) > 0.01 {
                    far_lit += 1;
                }
                if luma(near_pixel) > 0.01 {
                    near_lit += 1;
                }
                if close(both_pixel, far_pixel) && luma(both_pixel) > 0.01 {
                    both_far += 1;
                }
                if close(both_pixel, near_pixel) && luma(both_pixel) > 0.01 {
                    both_near += 1;
                }
            }
        }
        let total = (width as usize) * (height as usize);
        println!(
            "far photoreal bodycam {width}x{height}: far_lit={far_lit} near_lit={near_lit} both_far={both_far} both_near={both_near}"
        );
        assert!(far_lit > total / 20, "far photoreal pixels={far_lit}");
        assert!(near_lit > total / 40, "near photoreal pixels={near_lit}");
        assert!(
            both_far > total / 40 && both_near > total / 40,
            "handoff far={both_far} near={both_near}"
        );
        let far_center = pixel(&far_only, width as usize / 2, height as usize / 2);
        let near_center = pixel(&near_only, width as usize / 2, height as usize / 2);
        let both_center = pixel(&both, width as usize / 2, height as usize / 2);
        assert!(luma(far_center) > 0.01, "far center={far_center:?}");
        assert!(luma(near_center) > 0.01, "near center={near_center:?}");
        assert!(
            !close(far_center, near_center),
            "far and near photoreal shading differ: far={far_center:?} near={near_center:?}"
        );
        assert!(
            close(both_center, near_center),
            "near photoreal occludes far at handoff centre: both={both_center:?} near={near_center:?}"
        );
        // Wetness/clearcoat/puddle path: dry far differs from wet far on many pixels.
        let far_dry = render(true, false, &dry_camera_bind);
        let mut wet_diff_pixels = 0;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let wet = pixel(&far_only, x, y);
                let dry = pixel(&far_dry, x, y);
                if (wet.0 - dry.0).abs() + (wet.1 - dry.1).abs() + (wet.2 - dry.2).abs() > 0.01 {
                    wet_diff_pixels += 1;
                }
            }
        }
        println!("far photoreal wet/dry {width}x{height}: differing_pixels={wet_diff_pixels}");
        assert!(
            wet_diff_pixels > total / 100,
            "wetness/clearcoat/puddle shading should differ from dry: {wet_diff_pixels} pixels"
        );
        // Fast far-detail LOD must stay lit and close to the full-detail render (same
        // palette/wet/clearcoat/reflection/flashlight model, cheaper FBM/normal/dust).
        let far_fast = render(true, false, &fast_camera_bind);
        let mut fast_diff_pixels = 0;
        let mut fast_lit = 0usize;
        let mut fast_abs_diff = 0.0_f64;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let full = pixel(&far_only, x, y);
                let fast = pixel(&far_fast, x, y);
                if luma(fast) > 0.01 {
                    fast_lit += 1;
                }
                let delta =
                    (full.0 - fast.0).abs() + (full.1 - fast.1).abs() + (full.2 - fast.2).abs();
                if delta > 0.01 {
                    fast_diff_pixels += 1;
                }
                fast_abs_diff += f64::from(delta);
            }
        }
        let fast_center = pixel(&far_fast, width as usize / 2, height as usize / 2);
        println!(
            "far photoreal fast/full {width}x{height}: fast_lit={fast_lit} diff_pixels={fast_diff_pixels} mean_abs_delta={:.5} full_center={far_center:?} fast_center={fast_center:?}",
            fast_abs_diff / f64::from(total as u32)
        );
        assert!(luma(fast_center) > 0.01, "fast far center={fast_center:?}");
        assert!(
            fast_diff_pixels > total / 100,
            "fast LOD should visibly differ from full detail: {fast_diff_pixels} pixels"
        );
        // Round-27 coarse far macro light + sun-shadow: old (no-light sentinel) vs new
        // per-quad macro_light word; plus exact legacy equality for an empty light slice.
        let light_word = (1_u32 << 24) | (90_u32 << 8) | (180_u32 << 16); // sky 0.35, block 0.71, sun 0
        let light_slice = [light_word];
        let light_prepared = PreparedFarLod::try_pack_with_light(
            &[(pos, &far_mesh, light_slice.as_slice())],
            ChunkPos { x: 0, y: 0, z: 0 },
        )
        .unwrap();
        let light_quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal light quads"),
            contents: bytemuck::cast_slice(&light_prepared.quads),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let empty_slice: &[u32] = &[];
        let legacy_prepared = PreparedFarLod::try_pack_with_light(
            &[(pos, &far_mesh, empty_slice)],
            ChunkPos { x: 0, y: 0, z: 0 },
        )
        .unwrap();
        let legacy_quads = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("far photoreal legacy quads"),
            contents: bytemuck::cast_slice(&legacy_prepared.quads),
            usage: wgpu::BufferUsages::VERTEX,
        });
        // Old `try_pack` sentinel equals the empty-slice path (exact legacy default).
        assert_eq!(legacy_prepared.quads, prepared.quads);
        assert_eq!(legacy_prepared.bytes(), prepared.bytes());
        println!(
            "far macro light upload bytes {width}x{height}: legacy={} lit={} quads={} words=({} -> {})",
            prepared.bytes(),
            light_prepared.bytes(),
            light_prepared.quad_count(),
            legacy_prepared.quads[0].macro_light,
            light_prepared.quads[0].macro_light
        );
        // Both paths now use the 36-byte FarGpuQuad (4-byte macro_light attribute added to
        // the previous 32-byte layout); only the light word values differ.
        assert_eq!(legacy_prepared.bytes(), light_prepared.bytes());
        let render_lit = |far: &PreparedFarLod, far_buffer: &wgpu::Buffer| -> Vec<u8> {
            let staging = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("far light readback"),
                size: u64::from(row_bytes) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("far light pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &color_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(0.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pipelines::encode_far_layers(
                    &mut pass,
                    &far_pipeline,
                    &camera_bind,
                    &material_bind,
                    far_buffer,
                    &far.draws,
                    view_projection,
                    camera.eye,
                    false,
                );
                pass.set_pipeline(&photoreal_pipeline.opaque);
                pass.set_bind_group(0, &camera_bind, &[]);
                pass.set_bind_group(1, &material_bind, &[]);
                pass.set_vertex_buffer(0, near_quads.slice(..));
                pass.draw(0..6, 0..1);
            }
            encoder.copy_texture_to_buffer(
                color.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &staging,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row_bytes),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            let submission = queue.submit([encoder.finish()]);
            let (tx, rx) = std::sync::mpsc::channel();
            staging
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
            device
                .poll(wgpu::PollType::Wait {
                    submission_index: Some(submission),
                    timeout: None,
                })
                .unwrap();
            rx.recv().unwrap().unwrap();
            let mapped = staging.slice(..).get_mapped_range().unwrap();
            let pixels = mapped.to_vec();
            drop(mapped);
            staging.unmap();
            pixels
        };
        let lit_both = render_lit(&light_prepared, &light_quads);
        let legacy_both = render_lit(&legacy_prepared, &legacy_quads);
        assert_eq!(
            legacy_both, both,
            "empty light slice must reproduce legacy pixels exactly"
        );
        let mut lit_diff = 0usize;
        let mut lit_abs = 0.0_f64;
        let mut lit_sq = 0.0_f64;
        for y in 0..height as usize {
            for x in 0..width as usize {
                let old_far = pixel(&both, x, y);
                let new_far = pixel(&lit_both, x, y);
                let old_luma = luma(old_far);
                let new_luma = luma(new_far);
                if (old_luma - new_luma).abs() > 0.02 {
                    lit_diff += 1;
                }
                for (a, b) in [
                    (old_far.0, new_far.0),
                    (old_far.1, new_far.1),
                    (old_far.2, new_far.2),
                ] {
                    let delta = f64::from((a - b).abs());
                    lit_abs += delta;
                    lit_sq += delta * delta;
                }
            }
        }
        let channels = (width as usize * height as usize * 3) as f64;
        let lit_mean = lit_abs / channels;
        let lit_psnr = if lit_sq > 0.0 {
            10.0 * (3.0_f64 / (lit_sq / channels)).log10()
        } else {
            99.0
        };
        println!(
            "far macro light old-vs-new {width}x{height}: diff_pixels={lit_diff} mean_abs_delta_hdr={lit_mean:.5} psnr_db={lit_psnr:.2}"
        );
        assert!(
            lit_diff > total / 10,
            "coarse far light must visibly change far pixels: {lit_diff}"
        );
        assert!(lit_psnr > 12.0, "old-vs-new PSNR too low: {lit_psnr:.2}");
        if width == 1920 {
            let bench_far = |far_buffer: &wgpu::Buffer,
                             draws: &[super::super::far_lod::FarChunkDraws]|
             -> f64 {
                let run_once = |encoder: &mut wgpu::CommandEncoder| {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("far macro light cost pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &color_view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pipelines::encode_far_layers(
                        &mut pass,
                        &far_pipeline,
                        &camera_bind,
                        &material_bind,
                        far_buffer,
                        draws,
                        view_projection,
                        camera.eye,
                        false,
                    );
                };
                for _ in 0..2 {
                    let mut encoder = device.create_command_encoder(&Default::default());
                    run_once(&mut encoder);
                    queue.submit([encoder.finish()]);
                    let _ = device.poll(wgpu::PollType::wait_indefinitely());
                }
                let started = Instant::now();
                for _ in 0..40 {
                    let mut encoder = device.create_command_encoder(&Default::default());
                    run_once(&mut encoder);
                    let submission = queue.submit([encoder.finish()]);
                    device
                        .poll(wgpu::PollType::Wait {
                            submission_index: Some(submission),
                            timeout: None,
                        })
                        .unwrap();
                }
                started.elapsed().as_secs_f64() * 1000.0 / 40.0
            };
            let median = |mut values: Vec<f64>| -> f64 {
                values.sort_by(f64::total_cmp);
                values[values.len() / 2]
            };
            let mut old_samples = Vec::new();
            let mut new_samples = Vec::new();
            for _ in 0..3 {
                old_samples.push(bench_far(&far_quads, &prepared.draws));
                new_samples.push(bench_far(&light_quads, &light_prepared.draws));
            }
            let old_ms = median(old_samples.clone());
            let new_ms = median(new_samples.clone());
            println!(
                "far macro light offscreen GPU cost 1920x1080: legacy={old_ms:.3} ms/iter (samples={old_samples:?}) lit={new_ms:.3} ms/iter (samples={new_samples:?}) delta={:+.3} ms",
                new_ms - old_ms
            );
            assert!(
                new_ms < old_ms * 1.5 + 0.25,
                "coarse far light shader unexpectedly slow"
            );
        }
        // Scaled HDR scene target + bodycam post upscale: full vs 0.5 render scale.
        let full_post = crate::BodycamPostProcess::new(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            width,
            height,
        );
        let half_post = crate::BodycamPostProcess::new_with_scale(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            width,
            height,
            0.5,
        );
        let three_quarter_post = crate::BodycamPostProcess::new_with_scale(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            width,
            height,
            0.75,
        );
        let high_post = crate::BodycamPostProcess::new_with_scale(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            width,
            height,
            0.85,
        );
        let render_with_post =
            |post: &crate::BodycamPostProcess, near_fast: bool, far_fast: bool| -> Vec<u8> {
                let (render_w, render_h) = post.render_size();
                // Production parity: bodycam builds the camera uniform at the scaled render
                // size (viewport + view-proj); viewport.z/w select far/near LOD; assert + bind.
                let mut scaled_uniform = photoreal_camera_uniform(
                    render_w,
                    render_h,
                    camera,
                    &rig,
                    Vec3::new(16.0, 20.0, 30.0),
                    Vec3::new(0.0, -20.0, -14.0).normalize(),
                    0.65,
                );
                scaled_uniform.viewport[2] = if far_fast { 1.0 } else { 0.0 };
                scaled_uniform.viewport[3] = if near_fast { 1.0 } else { 0.0 };
                assert!(
                    scaled_uniform.viewport[..2] == [render_w as f32, render_h as f32]
                        && scaled_uniform.view_proj
                            == perspective_camera_view_projection(render_w, render_h, camera)
                                .to_cols_array_2d(),
                    "scaled camera uniform must match the scaled HDR target"
                );
                let scaled_camera_buffer =
                    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("bodycam scale camera"),
                        contents: bytemuck::bytes_of(&scaled_uniform),
                        usage: wgpu::BufferUsages::UNIFORM,
                    });
                let camera_bind = create_camera_bind_group(
                    &device,
                    &photoreal_camera_layout,
                    &scaled_camera_buffer,
                    &chunk_meta,
                    &light_data,
                );
                let vp = perspective_camera_view_projection(render_w, render_h, camera);
                let out = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("bodycam scale post output"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let out_view = out.create_view(&Default::default());
                let out_row = width * 4;
                let staging = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("bodycam scale readback"),
                    size: u64::from(out_row) * u64::from(height),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let mut encoder = device.create_command_encoder(&Default::default());
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("bodycam scale HDR pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: post.hdr_view(),
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: post.depth_view(),
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pipelines::encode_far_layers(
                        &mut pass,
                        &far_pipeline,
                        &camera_bind,
                        &material_bind,
                        &far_quads,
                        &prepared.draws,
                        vp,
                        camera.eye,
                        false,
                    );
                    pass.set_pipeline(&photoreal_pipeline.opaque);
                    pass.set_bind_group(0, &camera_bind, &[]);
                    pass.set_bind_group(1, &material_bind, &[]);
                    pass.set_vertex_buffer(0, near_quads.slice(..));
                    pass.draw(0..6, 0..1);
                }
                post.encode(&mut encoder, &out_view);
                encoder.copy_texture_to_buffer(
                    out.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &staging,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(out_row),
                            rows_per_image: Some(height),
                        },
                    },
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
                let submission = queue.submit([encoder.finish()]);
                let (tx, rx) = std::sync::mpsc::channel();
                staging
                    .slice(..)
                    .map_async(wgpu::MapMode::Read, move |result| tx.send(result).unwrap());
                device
                    .poll(wgpu::PollType::Wait {
                        submission_index: Some(submission),
                        timeout: None,
                    })
                    .unwrap();
                rx.recv().unwrap().unwrap();
                let mapped = staging.slice(..).get_mapped_range().unwrap();
                let pixels = mapped.to_vec();
                drop(mapped);
                staging.unmap();
                pixels
            };
        let full_img = render_with_post(&full_post, false, false);
        let compare_scale = |post: &crate::BodycamPostProcess,
                             near_fast: bool,
                             far_fast: bool|
         -> (usize, usize, f64, f64) {
            let img = render_with_post(post, near_fast, far_fast);
            let mut scale_diff = 0usize;
            let mut lit = 0usize;
            let mut abs_sum = 0.0_f64;
            let mut sq_sum = 0.0_f64;
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let offset = (y * width as usize + x) * 4;
                    let full_p = &full_img[offset..offset + 3];
                    let scaled_p = &img[offset..offset + 3];
                    let scaled_luma =
                        (f64::from(scaled_p[0]) + f64::from(scaled_p[1]) + f64::from(scaled_p[2]))
                            / 3.0;
                    if scaled_luma > 4.0 {
                        lit += 1;
                    }
                    let mut pixel_delta = 0.0_f64;
                    for channel in 0..3 {
                        let delta =
                            (f64::from(full_p[channel]) - f64::from(scaled_p[channel])).abs();
                        pixel_delta += delta;
                        abs_sum += delta;
                        sq_sum += delta * delta;
                    }
                    if pixel_delta > 9.0 {
                        scale_diff += 1;
                    }
                }
            }
            let channels = (width as usize * height as usize * 3) as f64;
            let mean_abs = abs_sum / channels;
            let mse = sq_sum / channels;
            let psnr = if mse > 0.0 {
                10.0 * (255.0_f64 * 255.0_f64 / mse).log10()
            } else {
                99.0
            };
            (scale_diff, lit, mean_abs, psnr)
        };
        // Quality presets vs full reference (`full` 1.0/full/full): high = 0.85 scale,
        // near-LOD = near shader fast at 1.0, balanced = 0.75 + near/far LOD,
        // performance = 0.5 + near/far LOD (reduced vegetation is CPU instance count only;
        // see NativePlants tier test). Far LOD visual delta is also measured above.
        let scenarios: [(&str, &crate::BodycamPostProcess, bool, bool); 6] = [
            ("high 0.85/full", &high_post, false, false),
            ("scale 0.75/full", &three_quarter_post, false, false),
            ("scale 0.5/full", &half_post, false, false),
            ("near-LOD 1.0/full-far", &full_post, true, false),
            (
                "balanced 0.75+near/far-LOD",
                &three_quarter_post,
                true,
                true,
            ),
            ("performance 0.5+near/far-LOD", &half_post, true, true),
        ];
        for (label, post, near_fast, far_fast) in scenarios {
            let (scale_diff, lit, mean_abs, psnr) = compare_scale(post, near_fast, far_fast);
            println!(
                "bodycam quality {label} 1.0-vs {width}x{height}: lit={lit} diff_pixels={scale_diff} mean_abs_delta={mean_abs:.3} psnr_db={psnr:.2}"
            );
            assert!(lit > total / 20, "scaled bodycam output lit={lit}");
            let min_diff = if near_fast && !far_fast {
                1
            } else {
                total / 200
            };
            assert!(
                scale_diff > min_diff,
                "quality tier must differ from full ({label}): {scale_diff} pixels"
            );
            assert!(
                mean_abs > 0.02 && mean_abs < 40.0 && psnr > 18.0,
                "quality tier ({label}) should stay close: mean_abs={mean_abs:.3} psnr={psnr:.2}"
            );
        }
        // Offscreen near-shader cost: near-only full vs near-LOD (no readback per frame,
        // GPU submit+poll per iteration; relative comparison only, not windowed GPU time).
        if width == 1920 {
            let mut near_fast_uniform = photoreal_camera_uniform(
                width,
                height,
                camera,
                &rig,
                Vec3::new(16.0, 20.0, 30.0),
                Vec3::new(0.0, -20.0, -14.0).normalize(),
                0.65,
            );
            near_fast_uniform.viewport[3] = 1.0;
            let near_fast_camera_buffer =
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("bodycam near-LOD cost camera"),
                    contents: bytemuck::bytes_of(&near_fast_uniform),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
            let near_fast_camera_bind = create_camera_bind_group(
                &device,
                &photoreal_camera_layout,
                &near_fast_camera_buffer,
                &chunk_meta,
                &light_data,
            );
            let bench_near = |camera_bind: &wgpu::BindGroup, iterations: u32| -> f64 {
                let run_once = |encoder: &mut wgpu::CommandEncoder| {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("bodycam near cost pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &color_view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(0.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_pipeline(&photoreal_pipeline.opaque);
                    pass.set_bind_group(0, camera_bind, &[]);
                    pass.set_bind_group(1, &material_bind, &[]);
                    pass.set_vertex_buffer(0, near_quads.slice(..));
                    pass.draw(0..6, 0..1);
                };
                for _ in 0..2 {
                    let mut encoder = device.create_command_encoder(&Default::default());
                    run_once(&mut encoder);
                    queue.submit([encoder.finish()]);
                    let _ = device.poll(wgpu::PollType::wait_indefinitely());
                }
                let started = Instant::now();
                for _ in 0..iterations {
                    let mut encoder = device.create_command_encoder(&Default::default());
                    run_once(&mut encoder);
                    let submission = queue.submit([encoder.finish()]);
                    device
                        .poll(wgpu::PollType::Wait {
                            submission_index: Some(submission),
                            timeout: None,
                        })
                        .unwrap();
                }
                started.elapsed().as_secs_f64() * 1000.0 / f64::from(iterations)
            };
            // Alternate the two shaders and compare medians, as the far cost above
            // does. Tests in other threads share this GPU, and one burst of their
            // work over a single long run of either shader decided the comparison.
            let median = |mut values: Vec<f64>| -> f64 {
                values.sort_by(f64::total_cmp);
                values[values.len() / 2]
            };
            let mut full_samples = Vec::new();
            let mut fast_samples = Vec::new();
            for _ in 0..9 {
                full_samples.push(bench_near(&camera_bind, 10));
                fast_samples.push(bench_near(&near_fast_camera_bind, 10));
            }
            let full_near_ms = median(full_samples.clone());
            let fast_near_ms = median(fast_samples.clone());
            println!(
                "bodycam near-shader offscreen cost 1920x1080: full={full_near_ms:.3} ms/iter (samples={full_samples:?}) near-LOD={fast_near_ms:.3} ms/iter (samples={fast_samples:?}) speedup={:.2}x",
                full_near_ms / fast_near_ms.max(1e-6)
            );
            assert!(
                fast_near_ms < full_near_ms * 1.1,
                "near-LOD should not be slower than full near shader: full={full_near_ms:.3} fast={fast_near_ms:.3}"
            );
        }
    }
    let validation_error = pollster::block_on(scope.pop());
    assert!(validation_error.is_none(), "{validation_error:?}");
}
