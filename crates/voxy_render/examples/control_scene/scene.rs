use super::*;
use geometry::{camera, check_oracle, globe, lights, markers, pennant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    NoCull,
    CpuSkin,
    Rest,
    Matte,
    NoLight,
    NoShadow,
    NoMarkers,
    Reverse,
    Fine,
}
pub struct Scene {
    pub stage_ns: [u64; 4],
    renderer: SceneRenderer,
    texture: SceneTexture,
    depth: ShadowMap,
    shadows: ShadowMap,
    caster_transforms: [ShadowTransform; 3],
    globe: SceneLodGeometry,
    quad: SceneGeometry,
    transforms: Vec<SceneTransform>,
    skinner: SceneSkinner,
    skin: SceneSkinInstance,
    instancer: SceneInstancer,
    batch: SceneInstanceBatch,
    spheres: Vec<(Vec3, f32)>,
    device: wgpu::Device,
    queue: wgpu::Queue,
}
#[derive(Default, serde::Serialize, Clone, Copy)]
pub struct Counts {
    pub visible: usize,
    pub culled: usize,
    pub levels: [usize; 2],
    pub indices: [u32; 2],
    pub glass: [usize; 2],
}
struct Item {
    model: Mat4,
    tint: [f32; 4],
    pbr: [f32; 2],
}
fn objects() -> [Item; 6] {
    let place =
        |x, y, z, r| Mat4::from_translation(Vec3::new(x, y, z)) * Mat4::from_scale(Vec3::splat(r));
    [
        Item {
            model: place(0., 0., 0., 22.) * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2),
            tint: [0.13, 0.19, 0.25, 1.],
            pbr: [0.68, 0.],
        },
        Item {
            model: place(-1.95, 1.17, 0., 1.17),
            tint: [0.95, 0.43, 0.14, 1.],
            pbr: [0.31, 0.86],
        },
        Item {
            model: place(3.6, 0.3, -2.8, 0.3),
            tint: [0.28, 0.86, 0.95, 1.],
            pbr: [0.39, 0.45],
        },
        Item {
            model: place(0.12, 0., 0.3, 1.),
            tint: [0.15, 0.85, 0.63, 1.],
            pbr: [0.55, 0.04],
        },
        Item {
            model: place(2.18, 1.17, 1.32, 1.53),
            tint: [0.05, 0.67, 1., 0.53],
            pbr: [0.35, 0.],
        },
        Item {
            model: place(1.85, 1.52, 0.5, 1.65),
            tint: [1., 0.27, 0.08, 0.62],
            pbr: [0.49, 0.],
        },
    ]
}
impl Scene {
    pub async fn new(host: &SceneSurface) -> Result<Self> {
        Self::with_renderer(
            host.device().clone(),
            host.queue().clone(),
            host.create_scene_renderer(),
        )
        .await
    }
    pub(super) async fn with_renderer(
        device: wgpu::Device,
        queue: wgpu::Queue,
        mut renderer: SceneRenderer,
    ) -> Result<Self> {
        let depth = ShadowMap::new(&device, W, H)?;
        let shadows = ShadowMap::new(&device, 1024, 1024)?;
        renderer
            .enable_shadowed_point_light(&device, &shadows, lights(true))
            .await?;
        let texture = renderer.upload_texture(&device, &queue, 1, 1, &[255; 4])?;
        let (mesh, lod) = globe()?;
        let globe = renderer.upload_lod_mesh(&device, &mesh, &lod)?;
        let quad = renderer.upload_mesh(
            &device,
            &SceneMesh::quad([1.; 4]).with_normals(vec![[0., 0., 1.]; 4])?,
        )?;
        let transforms = (0..6)
            .map(|_| renderer.create_transform(&device, Mat4::IDENTITY))
            .collect::<std::result::Result<_, _>>()?;
        let skinner = SceneSkinner::new(&renderer)?;
        let source = skinner.upload_source(Arc::new(pennant()?), 0, 1 << 20)?;
        let skin = skinner.create_instance(
            &renderer,
            source,
            &[Mat4::IDENTITY; 2],
            [1.; 4],
            0,
            1 << 20,
        )?;
        let items = objects();
        let light = lights(true).light_from_world;
        let [near, far, flag] =
            [1, 2, 3].map(|i| shadows.prepare_transform(light * items[i].model));
        let caster_transforms = [near?, far?, flag?];
        let instancer = SceneInstancer::new(&renderer);
        let spheres = markers();
        let batch = instancer.create_batch(
            &device,
            &vec![SceneInstanceData::new(Mat4::IDENTITY); spheres.len()],
        )?;
        Ok(Self {
            stage_ns: [0; 4],
            renderer,
            texture,
            depth,
            shadows,
            caster_transforms,
            globe,
            quad,
            transforms,
            skinner,
            skin,
            instancer,
            batch,
            spheres,
            device,
            queue,
        })
    }
    fn instances(&mut self, cam: SceneCamera, mode: Mode, verify: bool) -> Result<usize> {
        let vp = cam.view_projection()?;
        let visible = if mode == Mode::NoCull {
            (0..self.spheres.len()).collect()
        } else {
            cam.visible_spheres(&self.spheres)?
        };
        if verify {
            check_oracle(cam, &self.spheres, &visible)?;
        }
        let data = visible
            .iter()
            .map(|&i| {
                let world = Mat4::from_translation(self.spheres[i].0)
                    * Mat4::from_scale(Vec3::splat(0.156));
                let tint = if i % 5 == 2 {
                    [0.98, 0.52, 0.14, 1.]
                } else {
                    [0.035, 0.17, 0.29, 1.]
                };
                SceneInstanceData::with_tint(vp * world, tint)
            })
            .collect::<Vec<_>>();
        self.batch.update(&self.queue, &data)?;
        Ok(data.len())
    }
    fn material(&self, cam: SceneCamera, items: &[Item], mode: Mode) -> Result<()> {
        for (item, t) in items.iter().zip(&self.transforms) {
            t.update(&self.queue, cam.view_projection()? * item.model)?;
            t.update_view_position(&self.queue, cam.eye)?;
            t.update_scene_material(
                &self.queue,
                item.model,
                item.tint,
                LIGHT
                    .extend(if mode == Mode::NoLight { 0. } else { 164. })
                    .to_array(),
            )?;
            let [r, m] = if mode == Mode::Matte {
                [0.9, 0.]
            } else {
                item.pbr
            };
            t.update_pbr_material(&self.queue, r, m)?;
        }
        self.renderer
            .update_shadow_settings(&self.queue, lights(mode != Mode::NoShadow))?;
        Ok(())
    }
    fn level(&self, cam: SceneCamera, world: Mat4, mode: Mode) -> Result<(usize, &SceneGeometry)> {
        let bounds = cam
            .lod_bounds(world, -Vec3::ONE, Vec3::ONE)
            .map_err(lod_error)?;
        let policy = LodPolicy {
            target_pixels: if mode == Mode::Fine { 0.001 } else { 2.1 },
            hysteresis: 0.,
        };
        self.globe
            .select_for_camera(cam, bounds, [W, H], policy, None)
            .map_err(lod_error)
    }
    pub(super) fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        phase: f32,
        mode: Mode,
        verify: bool,
        timing: Option<FrameTimestamps<'_>>,
    ) -> Result<Counts> {
        let cam = camera(phase);
        let visible = self.instances(cam, mode, verify)?;
        let items = objects();
        self.material(cam, &items, mode)?;
        let joints = [
            Mat4::IDENTITY,
            Mat4::from_rotation_z(if mode == Mode::Rest {
                0.
            } else {
                0.35 * (phase * 2. + 1.).sin()
            }),
        ];
        let cpu;
        let posed = if mode == Mode::CpuSkin {
            let mesh = self
                .skin
                .source
                .mesh
                .posed_scene_mesh(&joints, Mat4::IDENTITY, [1.; 4])?;
            cpu = self.renderer.upload_mesh(&self.device, &mesh)?;
            &cpu
        } else {
            let pose = self.skinner.prepare_pose(&self.skin, &joints)?;
            self.skinner.encode_prepared_pose_profiled(
                &self.queue,
                encoder,
                &pose,
                timing.map(FrameTimestamps::compute_start),
            )?;
            self.skin.geometry()
        };
        let (a, near) = self.level(cam, items[1].model, mode)?;
        let (b, far) = self.level(cam, items[2].model, mode)?;
        let meshes = [&self.quad, near, far, posed, &self.quad, &self.quad];
        let [a_shadow, b_shadow, flag] = &self.caster_transforms;
        self.shadows.encode(
            encoder,
            &[a_shadow.draw(near)?, b_shadow.draw(far)?, flag.draw(posed)?],
        )?;
        let draw = |i: usize| SceneDraw {
            geometry: meshes[i],
            texture: &self.texture,
            transform: &self.transforms[i],
            overlay: false,
        };
        let depth = self.depth.view();
        self.renderer.encode(
            encoder,
            target,
            depth,
            wgpu::Color {
                r: 0.009,
                g: 0.022,
                b: 0.048,
                a: 1.,
            },
            &[0, 1, 2, 3].map(draw),
        );
        if mode != Mode::NoMarkers {
            self.instancer.encode_over(
                encoder,
                target,
                depth,
                &[SceneInstancedDraw {
                    geometry: &self.quad,
                    instances: &self.batch,
                    texture: &self.texture,
                    overlay: false,
                }],
            );
        }
        let mut glass = [4, 5];
        let distance =
            |i: usize| (items[i].model.w_axis.truncate() - cam.eye).dot(cam.target - cam.eye);
        glass.sort_by(|&i, &j| distance(j).total_cmp(&distance(i)));
        if mode == Mode::Reverse {
            glass.reverse();
        }
        let layers = glass.map(draw);
        if let Some(timing) = timing {
            self.renderer
                .encode_transparent_over_timed(encoder, target, depth, &layers, timing);
        } else {
            self.renderer
                .encode_transparent_over(encoder, target, depth, &layers);
        }
        Ok(Counts {
            visible,
            culled: self.spheres.len() - visible,
            levels: [a, b],
            indices: [near.index_count(), far.index_count()],
            glass,
        })
    }
    pub fn present(
        &mut self,
        host: &mut SceneSurface,
        phase: f32,
        mode: Mode,
        verify: bool,
        timing: Option<FrameTimestamps<'_>>,
    ) -> Result<Counts> {
        let mut counts = Counts::default();
        let begin = Instant::now();
        let mut acquired = begin;
        let mut encoded = begin;
        let outcome = host.render_custom(|encoder, target| -> Result<()> {
            acquired = Instant::now();
            counts = self.encode(encoder, target, phase, mode, verify, timing)?;
            encoded = Instant::now();
            Ok(())
        })?;
        let presented = Instant::now();
        if outcome != RenderOutcome::Presented {
            return Err(format!("unexpected surface result {outcome:?}").into());
        }
        self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(5)),
        })?;
        self.stage_ns = [
            acquired - begin,
            encoded - acquired,
            presented - encoded,
            presented.elapsed(),
        ]
        .map(|v| v.as_nanos() as u64);
        Ok(counts)
    }
}

#[test]
fn original_sweep_has_two_levels_and_no_false_culls() -> Result<()> {
    let (_, lod) = globe()?;
    let objects = objects();
    let spheres = markers();
    let mut seen = std::collections::BTreeSet::new();
    for i in 0..SAMPLES {
        let cam = camera(i as f32 * std::f32::consts::TAU / SAMPLES as f32);
        let visible = cam.visible_spheres(&spheres)?;
        assert!(visible.len() > 1 && visible.len() < spheres.len());
        check_oracle(cam, &spheres, &visible)?;
        seen.insert(visible);
        for (expected, item) in objects[1..=2].iter().enumerate() {
            let bounds = cam
                .lod_bounds(item.model, -Vec3::ONE, Vec3::ONE)
                .map_err(lod_error)?;
            let policy = LodPolicy {
                target_pixels: 2.1,
                hysteresis: 0.,
            };
            let actual = policy
                .select_for_camera(lod.levels(), cam, bounds, [W, H], None)
                .map_err(lod_error)?;
            assert_eq!(actual, expected, "frame {i}");
        }
    }
    assert!(seen.len() > 1);
    Ok(())
}
