//! Offscreen execution of the same SceneDemo lifecycle as hair_constructor.
use super::*;
use glam::Mat4;
use voxy_render::{GraphicsOptions, SceneRenderer};
use wgpu::TextureFormat;

#[test]
#[ignore = "requires a graphics adapter and full character assets"]
fn native_ribbon_animation_and_reload() -> DemoResult {
    exercise_scene(FemaleScene::animation()?, true)
}

#[test]
#[ignore = "requires a graphics adapter and full character assets"]
fn native_ribbon_default_animation() -> DemoResult {
    exercise_scene(FemaleScene::animation()?, false)
}

#[test]
#[ignore = "requires a graphics adapter and full character assets"]
fn native_ribbon_default_physics() -> DemoResult {
    exercise_scene(FemaleScene::new()?, false)
}

#[test]
#[ignore = "requires a graphics adapter and authored gait assets"]
fn native_physical_walk() -> DemoResult {
    exercise_scene(physical_hair()?, false)
}

#[test]
#[ignore = "requires a graphics adapter and authored gait assets"]
fn native_physical_zoom() -> DemoResult {
    run(physical_hair()?, false, true)
}

fn physical_hair() -> DemoResult<FemaleScene> {
    let preset = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/hair-presets/braid.json");
    let params = crate::hair_parameters::HairParameters::from_file(preset)?;
    FemaleScene::walk_with_hair(params)
}

#[test]
#[ignore = "requires a graphics adapter and full character assets"]
fn native_ribbon_distance_sweep() -> DemoResult {
    run(FemaleScene::animation()?, true, true)
}

fn exercise_scene(scene: FemaleScene, presets_enabled: bool) -> DemoResult {
    run(scene, presets_enabled, false)
}

fn run(mut scene: FemaleScene, presets_enabled: bool, sweep: bool) -> DemoResult {
    let presets = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/characters/hair-presets");
    let load = |name: &str| crate::hair_parameters::HairParameters::from_file(presets.join(name));
    if presets_enabled {
        scene = scene.with_hair_parameters(load("braid.json")?)?;
    }
    let walking = scene.female.gait_hair_physics;
    let rigid = !scene.female.hair_in_posed_space();
    assert!(scene.configure(DemoEnv { smoke: false }).msaa4);
    let instance = GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut capture = Capture::new(&mut scene, &device, &queue)?;
    let mut initial_count = 0;
    let start = scene.female.gpu_hair_surface_transform();
    let resident = scene.gpu.as_ref().unwrap().gpu_hair.as_ref();
    if let Some(hair) = resident {
        assert!(hair.view.is_some());
    }
    let tubes = resident.is_some();
    let ribbons = !tubes && std::env::var_os("VOXY_DISABLE_HAIR_RIBBONS").is_none();
    // Legacy combined mesh has a fixed allocation. Compare the first
    // eight frames of the same preset and exercise growth on ribbons only.
    // Optional full gait sequence for inspecting transient silhouette gaps.
    let sequence = walking && std::env::var_os("VOXY_HAIR_WALK_SEQUENCE").is_some();
    // Sweep on a moving groom, then move fully out of frame,
    // reveal, hide, and reveal again. Exercise both allocation directions.
    let distances = [
        0.86, 1.05, 1.5, 2.1, 3., 4.5, 6., 8., 12., 17., 24., 10., 5., 3., 1.5, 1., 1., 1., 1., 1.,
        // An offscreen cut while only a coarse subset is active, then the tail alone.
        24., 24., 1.,
    ];
    let mut counts = Vec::new();
    let force_full = std::env::var("VOXY_AUTO_LOD").as_deref() == Ok("off");
    let frames = if sweep {
        distances.len() as u32
    } else if sequence {
        36
    } else if !rigid {
        3
    } else if ribbons && presets_enabled {
        12
    } else {
        8
    };
    for frame in 0..frames {
        if sweep {
            scene.female.distance = distances[frame as usize];
            scene.female.show_hair = frame != 18;
        } else if presets_enabled && frame == 8 {
            scene.female.set_hair_parameters(load("soft-waves.json")?)?;
        }
        let clock = std::time::Instant::now();
        let count = capture.render(
            &mut scene,
            (&device, &queue, &adapter),
            frame,
            ribbons,
            sweep,
        )?;
        scene.presented(Presented {
            frame,
            size: SIZE,
            object_active: true,
            smoke: false,
        })?;
        counts.push(count);
        if frame == 0 {
            initial_count = count;
        }
        if !sweep {
            assert_eq!(count == initial_count, !presets_enabled || frame < 8);
        }
        eprintln!(
            "native ribbons={ribbons} frame={frame} indices={count} elapsed={:?}",
            clock.elapsed()
        );
        if sweep || sequence || frame == 0 || frame + 1 == frames || frame == 7 {
            let mode = if sweep {
                "zoom"
            } else if walking {
                "walk"
            } else if presets_enabled {
                "preset"
            } else if rigid {
                "animation"
            } else {
                "physics"
            };
            check_frame(&device, &queue, capture.resolved.texture(), mode, frame)?;
        }
    }
    if sweep {
        check_counts(&counts, tubes, ribbons, force_full);
    }
    if rigid {
        assert_ne!(start, scene.female.gpu_hair_surface_transform());
    } else {
        assert!(scene.female.simulate_hair);
        assert_eq!(scene.female.gpu_hair_surface_transform(), Mat4::IDENTITY);
    }
    assert!(pollster::block_on(scope.pop()).is_none());
    Ok(())
}

fn check_counts(counts: &[u32], tubes: bool, ribbons: bool, force_full: bool) {
    if tubes {
        assert_eq!(counts[18], 0);
        if voxy_render::VisibilityMode::configured() != voxy_render::VisibilityMode::Off {
            assert_eq!((counts[16], counts[21]), (0, 0));
            assert!(counts[22] > 0 && counts[22] < counts[19]);
        }
        if !force_full {
            assert!(counts[10] < counts[0]);
        }
    }
    if ribbons {
        assert!(counts[..11].windows(2).all(|p| p[0] >= p[1]));
        assert!(counts[10..16].windows(2).all(|p| p[0] <= p[1]));
        assert_eq!(counts[0], counts[19]);
        assert_eq!(counts[17], counts[19]);
        assert_eq!(counts[22], counts[0]);
        if !force_full {
            assert!(counts[10] <= counts[0] / 8);
        }
    }
}

const SIZE: [u32; 2] = [640, 768];
const FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

struct Capture {
    renderer: SceneRenderer,
    texture: SceneTexture,
    transform: voxy_render::SceneTransform,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolved: wgpu::TextureView,
}
impl Capture {
    fn new(
        scene: &mut FemaleScene,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> DemoResult<Self> {
        let format = FORMAT;
        let mut renderer = SceneRenderer::new_msaa4(device, format);
        let size = SIZE;
        let texture = scene
            .create(DemoGpu {
                device,
                queue,
                scene: &mut renderer,
                size,
                paused: false,
            })?
            .unwrap();
        let target = |format, sample_count| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    label: None,
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: if sample_count == 1 {
                        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
                    } else {
                        wgpu::TextureUsages::RENDER_ATTACHMENT
                    },
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let color = target(format, 4);
        let depth = target(TextureFormat::Depth32Float, 4);
        let resolved = target(format, 1);

        let transform = renderer.create_transform(device, Mat4::IDENTITY)?;

        Ok(Self {
            renderer,
            texture,
            transform,
            color,
            depth,
            resolved,
        })
    }
    fn await_publications(
        &mut self,
        scene: &mut FemaleScene,
        gpu: (&wgpu::Device, &wgpu::Queue, &wgpu::Adapter),
        ribbons: bool,
    ) -> DemoResult {
        let start = std::time::Instant::now();
        let time = |scene: &FemaleScene| {
            scene
                .gpu
                .as_ref()
                .unwrap()
                .worker_view
                .as_ref()
                .and_then(|v| v.time)
        };
        while time(scene).is_none() {
            self.render(scene, gpu, 16, ribbons, true)?;
            assert!(start.elapsed().as_secs() < 30);
        }
        if voxy_render::VisibilityMode::configured() != voxy_render::VisibilityMode::Off {
            let initial = time(scene).unwrap();
            while time(scene).unwrap() <= initial {
                self.render(scene, gpu, 16, ribbons, true)?;
                assert!(
                    start.elapsed().as_secs() < 30,
                    "worker did not publish a hidden pose"
                );
            }
            let state = scene.gpu.as_ref().unwrap();
            assert!(state.worker_frame.is_some());
            if let Some(r) = &state.ribbons {
                assert!(r.worker_pose.as_ref().unwrap().mesh.is_some());
            }
            if let Some(hair) = &state.gpu_hair {
                assert!(hair.dirty);
            }
            self.render(scene, gpu, 17, ribbons, true)?;
            let state = scene.gpu.as_ref().unwrap();
            assert!(state.worker_frame.is_none());
            if let Some(r) = &state.ribbons {
                assert!(r.worker_pose.as_ref().unwrap().mesh.is_none());
            }
            if let Some(hair) = &state.gpu_hair {
                assert!(!hair.dirty);
            }
        }
        Ok(())
    }

    fn check_upload(scene: &FemaleScene, frame: u32, ribbons: bool, sweep: bool, offscreen: bool) {
        let gpu = scene.gpu.as_ref().unwrap();
        if offscreen
            && voxy_render::VisibilityMode::configured() != voxy_render::VisibilityMode::Off
            && let Some(hair) = &gpu.gpu_hair
        {
            assert!(!hair.visible);
            if scene.full_model_worker.is_none() {
                assert!(hair.dirty);
            }
        }
        let state = gpu.ribbons.as_ref();
        assert_eq!(state.is_some(), ribbons);
        if let Some(state) = state {
            assert_eq!(&state.preset, scene.female.hair_parameters());
            if state.posed && !sweep && frame > 0 {
                match std::env::var("VOXY_RIBBON_UPLOAD").as_deref() {
                    Ok("verify") => assert!(state.pending && state.transfer.is_some()),
                    Ok("cpu") => assert!(!state.pending && state.transfer.is_none()),
                    _ => {}
                }
            }
        }
    }

    fn camera(
        scene: &FemaleScene,
        frame: u32,
        sweep: bool,
        object_world: Mat4,
        size: [u32; 2],
    ) -> DemoResult<(SceneCamera, bool)> {
        let mut camera = scene.camera(DemoView {
            aspect: size[0] as f32 / size[1] as f32,
            object_world,
        });
        let offscreen = sweep && matches!(frame, 16 | 21);
        if offscreen {
            // Move sideways in camera space. At yaw 1.1, translating
            // along world X also increases depth and can keep the actor
            // on screen even after a 25 m translation.
            let shift = (camera.target - camera.eye).cross(camera.up).normalize() * 25.;
            camera.eye += shift;
            camera.target += shift;
        } else if sweep && frame == 24 {
            camera.eye.x += 25.;
            camera.target.x += 25.;
        }
        if sweep && frame == 22 {
            camera.eye = glam::Vec3::new(0., 0.23, -0.88);
            camera.target = glam::Vec3::new(0., 0.23, 0.);
            if let voxy_render::SceneProjection::Perspective { vertical_fov, .. } =
                &mut camera.projection
            {
                *vertical_fov = 30_f32.to_radians();
            }
            let mvp = camera.view_projection()? * scene.female.gpu_hair_surface_transform();
            assert!(
                scene
                    .female
                    .ribbon_detail(mvp, size, Default::default())
                    .is_none()
            );
        }
        if sweep && (25..=29).contains(&frame) {
            // Keep the face in view while the character bobs or jumps. Test
            // the actual current head pose from both sides and behind.
            let direction = match frame {
                25 | 29 => glam::Vec3::Z,
                26 => glam::Vec3::X,
                27 => glam::Vec3::NEG_Z,
                _ => glam::Vec3::NEG_X,
            };
            let head = scene.female.gpu_hair_surface_transform();
            camera.target = head.transform_point3(glam::Vec3::new(0., 0.705, 0.046));
            camera.eye = camera.target + direction * 0.71;
            camera.up = glam::Vec3::Y;
            if let voxy_render::SceneProjection::Perspective { vertical_fov, .. } =
                &mut camera.projection
            {
                *vertical_fov = 30_f32.to_radians();
            }
        }
        Ok((camera, offscreen))
    }

    fn render(
        &mut self,
        scene: &mut FemaleScene,
        (device, queue, adapter): (&wgpu::Device, &wgpu::Queue, &wgpu::Adapter),
        frame: u32,
        ribbons: bool,
        sweep: bool,
    ) -> DemoResult<u32> {
        let Self {
            renderer,
            texture,
            transform,
            color,
            depth,
            resolved,
        } = self;
        let format = FORMAT;
        let size = SIZE;
        let object_world = Mat4::IDENTITY;
        let dt = 1. / 60.;
        let clock = std::time::Instant::now();
        let milliseconds = || clock.elapsed().as_secs_f64() * 1e3;
        scene.begin_frame(dt);
        scene.advance(DemoTick {
            elapsed: dt,
            dt,
            smoke: false,
            frame,
        })?;
        let advance = milliseconds();
        let (camera, offscreen) = Self::camera(scene, frame, sweep, object_world, size)?;
        transform.update(queue, camera.view_projection()?)?;
        scene.prepare(&mut DemoFrame {
            device,
            queue,
            adapter,
            color_format: format,
            scene: renderer,
            texture,
            world_transform: transform,
            camera,
            object_world,
            size,
            frame,
            paused: false,
            motion_vectors: false,
            trace_started: None,
        })?;
        let prepared = milliseconds();
        Self::check_upload(scene, frame, ribbons, sweep, offscreen);
        let gpu = scene.gpu.as_ref().unwrap();
        let groom = gpu.hair_geometry.as_ref().map(std::ptr::from_ref);
        let body_visible = gpu.body_visible;
        let parts = scene.frame(SharedDraw {
            texture,
            world_transform: transform,
            overlay_transform: transform,
        })?;
        let hidden = sweep
            && ((groom.is_some() && frame == 18)
                || (offscreen
                    && voxy_render::VisibilityMode::configured()
                        != voxy_render::VisibilityMode::Off));
        let count = if let Some(groom) = groom {
            // Independent eye/body draws may precede the hair.
            let hair = parts.draws.iter().find(|d| std::ptr::eq(d.geometry, groom));
            assert_eq!(hair.is_none(), hidden);
            if hidden && offscreen {
                assert!(!body_visible);
                assert!(parts.draws.iter().all(|d| d.overlay));
            }
            hair.map_or(0, |draw| draw.geometry.index_count())
        } else if hidden {
            assert!(parts.draws.iter().all(|d| d.overlay));
            0
        } else {
            parts.draws[0].geometry.index_count()
        };
        assert_eq!(count == 0, hidden);
        let mut encoder = device.create_command_encoder(&Default::default());
        if let Some(prepare) = parts.prepare {
            prepare(queue, &mut encoder)?;
        }
        renderer.encode_msaa4(
            &mut encoder,
            color,
            depth,
            resolved,
            wgpu::Color::BLACK,
            &parts.draws,
        )?;
        queue.submit([encoder.finish()]);
        let submitted = milliseconds();
        device.poll(wgpu::PollType::wait_indefinitely())?;
        if std::env::var_os("VOXY_FRAME_PROFILE").is_some() {
            eprintln!(
                "Walk frame={frame} advance_ms={advance:.3} prepare_ms={:.3} submit_ms={:.3} wait_ms={:.3}",
                prepared - advance,
                submitted - prepared,
                milliseconds() - submitted
            );
        }
        Ok(count)
    }
}

// Read back outside the measured frame. The 640-pixel row is already
// aligned to COPY_BYTES_PER_ROW_ALIGNMENT.
fn check_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    mode: &str,
    frame: u32,
) -> DemoResult {
    let row = texture.width() * 4;
    assert_eq!(row % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT, 0);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("native character readback"),
        size: u64::from(row) * u64::from(texture.height()),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(texture.height()),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (sender, receiver) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = sender.send(result);
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    receiver.recv()??;
    let pixels = slice.get_mapped_range()?;
    let lit = pixels.chunks_exact(4).filter(|p| p[0] > 20).count();
    if mode == "zoom" && matches!(frame, 16 | 21) {
        assert_eq!(lit, 0);
    } else {
        assert!(lit > if mode == "zoom" { 50 } else { 1000 });
    }
    if matches!(mode, "preset" | "walk" | "zoom")
        && let Some(dir) = std::env::var_os("VOXY_HAIR_TEST_FRAMES")
    {
        std::fs::write(
            std::path::PathBuf::from(dir).join(format!("{mode}-{frame}.rgba")),
            &*pixels,
        )?;
    }
    Ok(())
}

/// Run as separate processes with VOXY_GPU_BODY or VOXY_ASYNC_FULL.
/// VOXY_DISABLE_GPU_HAIR exercises the corresponding fallback contract.
#[test]
#[ignore = "requires a graphics adapter and full character assets"]
fn native_specialized_camera_cuts() -> DemoResult {
    let worker = std::env::var_os("VOXY_ASYNC_FULL").is_some();
    let preview = !worker && std::env::var_os("VOXY_GPU_BODY").is_none();
    let mut scene = if preview || worker {
        FemaleScene::secondary()?
    } else {
        FemaleScene::physical_stance()?
    };
    scene.configure(DemoEnv { smoke: false });
    let instance = GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut capture = Capture::new(&mut scene, &device, &queue)?;
    let gpu = scene.gpu.as_ref().unwrap();
    let ribbons = gpu.ribbons.is_some();
    let secondary = gpu.gpu_secondary.is_some();
    if std::env::var_os("VOXY_GPU_SECONDARY").is_some() {
        assert!(secondary);
    }
    if secondary {
        assert_eq!(
            ribbons,
            std::env::var_os("VOXY_DISABLE_HAIR_RIBBONS").is_none()
        );
    }
    let tubes = gpu.gpu_hair.is_some();
    if worker || std::env::var_os("VOXY_GPU_BODY").is_some() {
        assert_eq!(tubes, std::env::var_os("VOXY_DISABLE_GPU_HAIR").is_none());
        assert_eq!(
            ribbons,
            !tubes && std::env::var_os("VOXY_DISABLE_HAIR_RIBBONS").is_none()
        );
    }
    if worker {
        capture.await_publications(&mut scene, (&device, &queue, &adapter), ribbons)?;
    }
    let mut counts = Vec::new();
    for (frame, distance) in [
        (1, 1.),
        (10, 36.),
        (16, 1.),
        (17, 1.),
        (18, 1.),
        (19, 1.),
        (20, 24.),
        (21, 24.),
        (23, 1.),
        (24, 24.),
        (25, 0.71),
        (26, 0.71),
        (27, 0.71),
        (28, 0.71),
        (29, 0.71),
    ] {
        if frame >= 25 {
            if !secondary {
                continue;
            }
            for _ in 0..15 {
                scene.female.advance(1. / 60.)?;
            }
        }
        if (frame == 18 && worker && !tubes && !ribbons) || (frame == 24 && !worker) {
            continue;
        }
        scene.female.distance = distance;
        scene.female.show_hair = frame != 18;
        let count = capture.render(
            &mut scene,
            (&device, &queue, &adapter),
            frame,
            ribbons,
            true,
        )?;
        scene.presented(Presented {
            frame,
            size: SIZE,
            object_active: true,
            smoke: false,
        })?;
        counts.push(count);
        check_frame(&device, &queue, capture.resolved.texture(), "zoom", frame)?;
    }
    eprintln!("native special worker={worker} tubes={tubes} ribbons={ribbons} counts={counts:?}");
    if (ribbons || tubes) && voxy_render::LodPolicy::automatic().is_some() {
        assert!(counts[1] < counts[0]);
    }
    assert!(pollster::block_on(scope.pop()).is_none());
    Ok(())
}
