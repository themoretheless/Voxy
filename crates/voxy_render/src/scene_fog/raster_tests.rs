//! A fog pass that follows its light must show what a new one would.
use super::*;
use crate::{
    DirectionalShadowCamera, SceneGeometry, SceneMesh, SceneProjection, ShadowFilter,
    scene_pipelines_compiled,
};
use glam::{Mat4, Vec3};
use std::time::Duration;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: wgpu::Extent3d = wgpu::Extent3d {
    width: 64,
    height: 48,
    depth_or_array_layers: 1,
};
const FRAME: u64 = 256 * SIZE.height as u64;

struct Light {
    camera: DirectionalShadowCamera,
    direction: Vec3,
}

impl Light {
    fn settings(&self) -> ShadowSettings {
        self.camera.settings(self.direction).unwrap()
    }
}

/// Direction, covered area, resolution and filter change in turn, then the
/// first light returns.
fn lights() -> Vec<Light> {
    let camera = DirectionalShadowCamera {
        enabled: true,
        center: [0.; 3],
        extent: [6., 6., 12.],
        up: [0., 1., 0.],
        resolution: 64,
        bias: 0.002,
        filter: ShadowFilter::Hard,
    };
    let near = Vec3::new(0.5, 0.3, 1.).normalize();
    let far = Vec3::new(-0.6, 0.5, 1.).normalize();
    let light = |camera, direction| Light { camera, direction };
    let moved = DirectionalShadowCamera {
        center: [0.6, 0.2, 0.],
        extent: [2., 2., 12.],
        ..camera
    };
    let sharp = DirectionalShadowCamera {
        resolution: 256,
        ..moved
    };
    let soft = DirectionalShadowCamera {
        filter: ShadowFilter::Pcf5x5,
        ..sharp
    };
    vec![
        light(camera, near),
        light(camera, far),
        light(moved, far),
        light(sharp, far),
        light(soft, far),
        light(camera, near),
    ]
}

fn attachment(d: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::TextureView {
    d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: SIZE,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
    .create_view(&Default::default())
}

/// A small square floating in fog in front of a wall it can shade.
struct Stage {
    device: wgpu::Device,
    queue: wgpu::Queue,
    mesh: SceneGeometry,
    white: crate::SceneTexture,
    blocker: Mat4,
    transforms: [crate::SceneTransform; 2],
    worlds: [Mat4; 2],
    camera: SceneCamera,
    output: wgpu::TextureView,
    depth: wgpu::TextureView,
}

impl Stage {
    fn new() -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let uploads = SceneRenderer::new_lambert(&device, HDR);
        let camera = SceneCamera {
            eye: Vec3::new(0., 0., 5.),
            target: Vec3::ZERO,
            up: Vec3::Y,
            projection: SceneProjection::Orthographic {
                left: -2.,
                right: 2.,
                bottom: -1.5,
                top: 1.5,
                near: 0.1,
                far: 10.,
            },
        };
        let blocker = Mat4::from_translation(Vec3::new(0., 0., 0.8));
        let wall = Mat4::from_translation(Vec3::new(0., 0., -1.))
            * Mat4::from_scale(Vec3::new(5., 4., 1.));
        let worlds = [wall, blocker];
        let view_projection = camera.view_projection().unwrap();
        Self {
            mesh: uploads
                .upload_mesh(&device, &SceneMesh::quad([1.; 4]))
                .unwrap(),
            white: uploads
                .upload_texture(&device, &queue, 1, 1, &[255; 4])
                .unwrap(),
            blocker,
            transforms: worlds.map(|w| {
                uploads
                    .create_transform(&device, view_projection * w)
                    .unwrap()
            }),
            worlds,
            camera,
            output: attachment(&device, FORMAT),
            depth: attachment(&device, wgpu::TextureFormat::Depth32Float),
            device,
            queue,
        }
    }

    fn light(&self, direction: Vec3) {
        let view_projection = self.camera.view_projection().unwrap();
        for (transform, world) in self.transforms.iter().zip(self.worlds) {
            transform
                .update_scene_material(
                    &self.queue,
                    view_projection * world,
                    [1.; 4],
                    direction.extend(0.8).to_array(),
                )
                .unwrap();
        }
    }

    fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pass: &mut RasterFogPass,
        map: &ShadowMap,
        light: &Light,
    ) {
        let caster = map
            .prepare(&self.mesh, light.settings().light_from_world * self.blocker)
            .unwrap();
        map.encode(encoder, &[caster]).unwrap();
        let draws = self.transforms.each_ref().map(|transform| SceneDraw {
            geometry: &self.mesh,
            texture: &self.white,
            transform,
            overlay: false,
        });
        pass.encode(encoder, &self.output, &self.depth, self.view(&draws, light))
            .unwrap();
    }

    fn view<'a>(&self, draws: &'a [SceneDraw<'a>], light: &Light) -> RasterFogView<'a> {
        RasterFogView {
            camera: self.camera,
            draws,
            grid: ExtinctionGridView {
                origin: [-2., -1.5, -1.],
                spacing: [4., 3., 3.],
                shape: [1; 3],
                extinction_m_inverse: &[0.4],
            },
            scattering: Some(DirectionalScatteringOptions {
                direction_to_light: light.direction.to_array(),
                irradiance_rgb: [2.; 3],
                albedo: 0.8,
                asymmetry: 0.1,
                samples: 32,
            }),
        }
    }

    fn copy(&self, encoder: &mut wgpu::CommandEncoder, buffer: &wgpu::Buffer, index: u64) {
        encoder.copy_texture_to_buffer(
            self.output.texture().as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: index * FRAME,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(SIZE.height),
                },
            },
            SIZE,
        );
    }

    fn buffer(&self, frames: u64) -> wgpu::Buffer {
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: frames * FRAME,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        })
    }

    fn read(&self, encoder: wgpu::CommandEncoder, buffer: &wgpu::Buffer) -> Vec<Vec<u8>> {
        let submitted = self.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submitted),
                timeout: Some(Duration::from_secs(10)),
            })
            .unwrap();
        rx.recv_timeout(Duration::from_secs(1)).unwrap().unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap();
        bytes
            .chunks_exact(FRAME as usize)
            .map(<[u8]>::to_vec)
            .collect()
    }

    fn shot(&self, pass: &mut RasterFogPass, map: &ShadowMap, light: &Light) -> Vec<u8> {
        self.light(light.direction);
        let buffer = self.buffer(1);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode(&mut encoder, pass, map, light);
        self.copy(&mut encoder, &buffer, 0);
        self.read(encoder, &buffer).remove(0)
    }

    fn map(&self, light: &Light) -> ShadowMap {
        let size = light.camera.resolution;
        ShadowMap::new(&self.device, size, size).unwrap()
    }

    fn pass(&self, map: &ShadowMap, light: &Light) -> RasterFogPass {
        RasterFogPass::new(&self.device, FORMAT, Some((map, light.settings()))).unwrap()
    }
}

#[test]
#[ignore = "requires a physical GPU; compares fog pixels"]
fn moving_the_light_compiles_nothing_and_matches_a_new_pass() {
    let stage = Stage::new();
    let scope = stage.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let lights = lights();
    let mut map = stage.map(&lights[0]);
    let mut kept = stage.pass(&map, &lights[0]);
    let mut shots = Vec::new();
    for (step, light) in lights.iter().enumerate() {
        let before = scene_pipelines_compiled();
        let size = light.camera.resolution;
        if map.texture().width() != size {
            map = map.with_size(size, size).unwrap();
        }
        kept.update_shadow(&map, light.settings()).unwrap();
        let moved = stage.shot(&mut kept, &map, light);
        assert_eq!(
            scene_pipelines_compiled(),
            before,
            "compiled in step {step}"
        );
        let fresh_map = stage.map(light);
        let fresh = stage.shot(&mut stage.pass(&fresh_map, light), &fresh_map, light);
        assert!(scene_pipelines_compiled() > before, "nothing was counted");
        assert!(moved == fresh, "step {step} differs from a new pass");
        shots.push(moved);
    }
    for (step, pair) in shots.windows(2).enumerate() {
        assert!(pair[0] != pair[1], "step {step} left the picture unchanged");
    }
    assert!(shots.first() == shots.last(), "the light did not come back");
    assert!(pollster::block_on(scope.pop()).is_none());
}

#[test]
#[ignore = "requires a physical GPU; compares fog pixels"]
fn recorded_frames_keep_their_shadow_and_rejected_updates_change_nothing() {
    let stage = Stage::new();
    let scope = stage.device.push_error_scope(wgpu::ErrorFilter::Validation);
    // Same direction and map size, so both frames fit into one submission.
    let [_, first, second, ..] = <[Light; 6]>::try_from(lights()).ok().unwrap();
    let map = stage.map(&first);
    let expected = [&first, &second].map(|l| stage.shot(&mut stage.pass(&map, l), &map, l));
    assert_ne!(expected[0], expected[1]);

    let mut pass = stage.pass(&map, &first);
    let revision = pass.world.lighting_revision();
    pass.update_shadow(&map, first.settings()).unwrap();
    assert_eq!(pass.world.lighting_revision(), revision, "nothing changed");

    let buffer = stage.buffer(2);
    let mut encoder = stage.device.create_command_encoder(&Default::default());
    for (index, light) in [&first, &second].into_iter().enumerate() {
        pass.update_shadow(&map, light.settings()).unwrap();
        stage.encode(&mut encoder, &mut pass, &map, light);
        stage.copy(&mut encoder, &buffer, index as u64);
    }
    assert_eq!(stage.read(encoder, &buffer), expected);

    let revision = pass.world.lighting_revision();
    let flat = ShadowSettings {
        light_from_world: Mat4::ZERO,
        ..first.settings()
    };
    let biased = ShadowSettings {
        bias: 2.,
        ..first.settings()
    };
    let foreign = Stage::new().map(&first);
    assert!(pass.update_shadow(&map, flat).is_err());
    assert!(pass.update_shadow(&map, biased).is_err());
    assert!(pass.update_shadow(&foreign, first.settings()).is_err());
    assert_eq!(pass.world.lighting_revision(), revision);
    assert_eq!(stage.shot(&mut pass, &map, &second), expected[1]);

    let mut plain = RasterFogPass::new(&stage.device, FORMAT, None).unwrap();
    assert!(plain.update_shadow(&map, first.settings()).is_err());
    assert!(pollster::block_on(scope.pop()).is_none());
}
