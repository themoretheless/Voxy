use super::super::lod::{PRIMARY_VIEW, SECONDARY_VIEW};
use super::*;
use crate::loader::lod::test_support;
use crate::loader::{LoadedPlayerProject, build_player_registry};
use crate::render::OffscreenRenderer;
use crate::runtime::StandaloneRuntime;
use glam::{Mat4, Vec3};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use voxy_assets::AssetId;
use voxy_model_runtime::{ModelAnimation, ModelInstance};
use voxy_render::SceneProjection;

const BUDGET: u64 = 256 << 20;

struct Fixture {
    models: Models,
    animations: AnimationRuntime,
    graph: SceneGraph,
    slots: Vec<DrawSlot>,
}

impl Fixture {
    fn new(device: &wgpu::Device, renderer: &SceneRenderer, count: usize) -> Self {
        let raw = include_bytes!("../../../voxy_render/examples/assets/fox/Fox.glb");
        let asset = ModelAsset::parse_animated(raw, &[], Default::default()).unwrap();
        let key = ("fox".to_string(), None);
        let models = BTreeMap::from([(
            key.clone(),
            UploadedModel {
                animated: Some(Arc::new(asset)),
                animated_textures: vec![],
                parts: vec![],
                skinned_lod: None,
            },
        )]);
        let mut graph = SceneGraph::new(count);
        let slots = (0..count)
            .map(|i| {
                let owner = graph.spawn(None, Default::default()).unwrap();
                graph
                    .insert_component(
                        owner,
                        ModelInstance {
                            asset: AssetId(key.0.clone()),
                        },
                    )
                    .unwrap();
                graph
                    .insert_component(
                        owner,
                        ModelAnimation {
                            clip: Some(i % 3),
                            ..Default::default()
                        },
                    )
                    .unwrap();
                let transform = || renderer.create_transform(device, Mat4::IDENTITY).unwrap();
                DrawSlot {
                    owner,
                    asset: key.clone(),
                    transforms: Vec::new(),
                    secondary: Vec::new(),
                    animation_transform: transform().into(),
                    animation_secondary: transform().into(),
                }
            })
            .collect();
        Self {
            models,
            animations: Default::default(),
            graph,
            slots,
        }
    }

    fn advance_to(&mut self, time: f32) -> Result<(), String> {
        let asset = self.models[&self.slots[0].asset].animated.as_ref().unwrap();
        let models = BTreeMap::from([(AssetId("fox".into()), asset.clone())]);
        while (self.animations.serial() as f32) < time * 16. {
            self.animations = self
                .animations
                .prepare(&self.graph, &models, 1. / 16.)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn stage_stale_revision(&mut self) -> (String, Option<u32>) {
        let previous_key = self.slots[1].asset.clone();
        let stale_key = ("stale".to_owned(), None);
        let stale = self.models[&previous_key]
            .animated
            .as_ref()
            .unwrap()
            .as_ref()
            .clone();
        self.models.insert(
            stale_key.clone(),
            UploadedModel {
                animated: Some(Arc::new(stale)),
                animated_textures: vec![],
                parts: vec![],
                skinned_lod: None,
            },
        );
        self.slots[1].asset = stale_key;
        previous_key
    }

    fn scene(&self) -> Scene<'_> {
        Scene {
            slots: &self.slots,
            models: &self.models,
            graph: &self.graph,
            animations: &self.animations,
        }
    }
}

fn gpu() -> (wgpu::Device, wgpu::Queue, SceneRenderer) {
    let instance = voxy_render::GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    (device, queue, renderer)
}

fn camera_at(distance: f32, near: f32) -> SceneCamera {
    SceneCamera {
        eye: Vec3::new(0.5, 0.5, distance),
        target: Vec3::new(0.5, 0.5, 0.0),
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: std::f32::consts::FRAC_PI_3,
            aspect: 960.0 / 540.0,
            near,
            far: 100_000.0,
        },
    }
}

struct SkinnedFixture {
    models: Models,
    graph: SceneGraph,
    slots: Vec<DrawSlot>,
    animations: AnimationRuntime,
}

impl SkinnedFixture {
    fn new(device: &wgpu::Device, renderer: &SceneRenderer, count: usize) -> Self {
        let (model, lod) = test_support::skinned_fixture();
        Self::from_parts(device, renderer, count, model, lod)
    }

    fn new_morph(
        device: &wgpu::Device,
        renderer: &SceneRenderer,
        count: usize,
        weight: f32,
        bound: f32,
    ) -> Self {
        let glb = test_support::skinned_glb_with_morph_weight(weight);
        let (model, lod) = test_support::morph_skinned_fixture(&glb, bound);
        Self::from_parts(device, renderer, count, model, lod)
    }

    fn from_parts(
        device: &wgpu::Device,
        renderer: &SceneRenderer,
        count: usize,
        model: Arc<ModelAsset>,
        lod: Arc<voxy_render::SkinnedLodMesh>,
    ) -> Self {
        let key = ("skinned".to_owned(), None);
        let models = BTreeMap::from([(
            key.clone(),
            UploadedModel {
                animated: Some(model),
                animated_textures: vec![],
                parts: vec![],
                skinned_lod: Some(lod),
            },
        )]);
        let mut graph = SceneGraph::new(count);
        let transform = || renderer.create_transform(device, Mat4::IDENTITY).unwrap();
        let slots = (0..count)
            .map(|_| DrawSlot {
                owner: graph.spawn(None, Default::default()).unwrap(),
                asset: key.clone(),
                transforms: Vec::new(),
                secondary: Vec::new(),
                animation_transform: transform().into(),
                animation_secondary: transform().into(),
            })
            .collect();
        Self {
            models,
            graph,
            slots,
            animations: Default::default(),
        }
    }

    fn scene(&self) -> Scene<'_> {
        Scene {
            slots: &self.slots,
            models: &self.models,
            graph: &self.graph,
            animations: &self.animations,
        }
    }

    fn enable_animation(&mut self) {
        let owner = self.slots[0].owner;
        self.graph
            .insert_component(
                owner,
                ModelInstance {
                    asset: AssetId("skinned".into()),
                },
            )
            .unwrap();
        self.graph
            .insert_component(
                owner,
                ModelAnimation {
                    clip: Some(0),
                    ..Default::default()
                },
            )
            .unwrap();
    }

    fn advance_to(&mut self, time: f32) -> Result<(), String> {
        let revisions: BTreeMap<_, _> = self
            .models
            .iter()
            .map(|(key, model)| {
                (
                    AssetId(key.0.clone()),
                    model.animated.clone().expect("animated fixture"),
                )
            })
            .collect();
        while (self.animations.serial() as f32) < time * 16. {
            self.animations = self
                .animations
                .prepare(&self.graph, &revisions, 1. / 16.)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one CPU selection, budget, near-plane, query and eviction scenario"
)]
fn cpu_skinned_lod_selects_per_view_respects_budget_and_evicts() {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let fixture = SkinnedFixture::new(&device, &renderer, 1);
    let mut skins = Skins::upload(
        &renderer,
        &fixture.slots,
        &fixture.models,
        BUDGET,
        Backend::Cpu,
    )
    .unwrap();
    let worlds = vec![Some(Mat4::IDENTITY)];
    let mut views = vec![
        (PRIMARY_VIEW, camera_at(1000., 0.1), [960, 540]),
        (SECONDARY_VIEW, camera_at(1.0, 0.1), [960, 540]),
    ];
    let prepare = |skins: &mut Skins, fixture: &SkinnedFixture| {
        skins
            .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
            .unwrap();
    };
    prepare(&mut skins, &fixture);
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    {
        let owner = &skins.owners[0];
        assert_eq!(owner.lod_history, [Some(1), Some(0)]);
        assert!(matches!(
            owner.lod_levels.get(&1),
            Some(SkinnedLodGeometry::Cpu(_))
        ));
        assert_eq!(
            skins
                .geometry_for_view(0, 0, PRIMARY_VIEW)
                .unwrap()
                .index_count(),
            3
        );
        assert_eq!(
            skins
                .geometry_for_view(0, 0, SECONDARY_VIEW)
                .unwrap()
                .index_count(),
            6
        );
    }
    // A base-only budget denies the optional level after the CPU backend
    // invalidates pose-dependent levels, and both views fall back to base.
    let base_budget = skins.resident + skins.owners[0].current.baked_bytes;
    prepare(&mut skins, &fixture);
    skins.budget = base_budget;
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    {
        let owner = &skins.owners[0];
        assert_eq!(owner.lod_history, [Some(0), Some(0)]);
        assert!(owner.lod_levels.is_empty());
        assert_eq!(
            skins
                .geometry_for_view(0, 0, PRIMARY_VIEW)
                .unwrap()
                .index_count(),
            6
        );
    }
    // Restoring the budget re-admits the coarse level for the far view.
    skins.budget = BUDGET;
    prepare(&mut skins, &fixture);
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(1), Some(0)]);
    assert!(skins.owners[0].lod_levels.contains_key(&1));

    // Near-plane primary crossing falls back to base while the far secondary
    // view keeps its selected coarse level.
    views[0].1 = camera_at(0.05, 0.1);
    views[1].1 = camera_at(1000., 0.1);
    prepare(&mut skins, &fixture);
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(0), Some(1)]);
    assert_eq!(
        skins
            .geometry_for_view(0, 0, PRIMARY_VIEW)
            .unwrap()
            .index_count(),
        6
    );
    assert_eq!(
        skins
            .geometry_for_view(0, 0, SECONDARY_VIEW)
            .unwrap()
            .index_count(),
        3
    );

    // An invalid secondary camera query falls back to base for that view.
    views[0].1 = camera_at(1000., 0.1);
    views[1].1 = SceneCamera {
        projection: SceneProjection::Perspective {
            vertical_fov: std::f32::consts::FRAC_PI_3,
            aspect: 960.0 / 540.0,
            near: 0.0,
            far: 100_000.0,
        },
        ..camera_at(1000., 0.1)
    };
    prepare(&mut skins, &fixture);
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(1), Some(0)]);

    // Closing the secondary view clears its history; a near primary evicts the
    // now-unrequested coarse level.
    views.truncate(1);
    prepare(&mut skins, &fixture);
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(1), None]);
    views[0].1 = camera_at(1.0, 0.1);
    prepare(&mut skins, &fixture);
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(0), None]);
    assert!(skins.owners[0].lod_levels.is_empty());
}

#[test]
fn cpu_skinned_lod_budget_and_residency_are_per_owner() {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let fixture = SkinnedFixture::new(&device, &renderer, 2);
    let mut skins = Skins::upload(
        &renderer,
        &fixture.slots,
        &fixture.models,
        BUDGET,
        Backend::Cpu,
    )
    .unwrap();
    let views = vec![(PRIMARY_VIEW, camera_at(1.0, 0.1), [960, 540])];
    let far = Mat4::from_translation(Vec3::new(0.0, 0.0, -1000.0));
    let prepare = |skins: &mut Skins, fixture: &SkinnedFixture| {
        skins
            .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
            .unwrap();
    };
    let worlds = vec![Some(Mat4::IDENTITY), Some(far)];
    prepare(&mut skins, &fixture);
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(0), None]);
    assert_eq!(skins.owners[1].lod_history, [Some(1), None]);
    assert!(skins.owners[0].lod_levels.is_empty());
    assert!(skins.owners[1].lod_levels.contains_key(&1));
    assert_eq!(
        skins
            .geometry_for_view(0, 0, PRIMARY_VIEW)
            .unwrap()
            .index_count(),
        6
    );
    assert_eq!(
        skins
            .geometry_for_view(1, 0, PRIMARY_VIEW)
            .unwrap()
            .index_count(),
        3
    );

    // Swapping instance worlds swaps residency and evicts the other owner's level.
    let worlds = vec![Some(far), Some(Mat4::IDENTITY)];
    prepare(&mut skins, &fixture);
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(1), None]);
    assert_eq!(skins.owners[1].lod_history, [Some(0), None]);
    assert!(skins.owners[0].lod_levels.contains_key(&1));
    assert!(skins.owners[1].lod_levels.is_empty());
}

#[test]
fn skinned_lod_selection_uses_hysteresis_dead_band() {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let fixture = SkinnedFixture::new(&device, &renderer, 1);
    let mut skins = Skins::upload(
        &renderer,
        &fixture.slots,
        &fixture.models,
        BUDGET,
        Backend::Cpu,
    )
    .unwrap();
    let worlds = vec![Some(Mat4::IDENTITY)];
    let far_views = vec![(PRIMARY_VIEW, camera_at(1000., 0.1), [960, 540])];
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    skins
        .select_lod(&renderer, &device, &worlds, &far_views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(1), None]);
    let (distance, fresh) = {
        let prepared = skins.owners[0].prepared_lod.as_ref().unwrap();
        let mut candidate = None;
        for step in 0..2000 {
            let distance = 100.0 + step as f32 * 0.5;
            let camera = camera_at(distance, 0.1);
            let fresh = prepared
                .select_for_camera(camera, [960, 540], MODEL_LOD_POLICY, None)
                .unwrap();
            let held = prepared
                .select_for_camera(camera, [960, 540], MODEL_LOD_POLICY, Some(1))
                .unwrap();
            if fresh == 0 && held == 1 {
                candidate = Some((distance, fresh));
                break;
            }
        }
        candidate.expect("fixture has a hysteresis dead band")
    };
    let views = vec![(PRIMARY_VIEW, camera_at(distance, 0.1), [960, 540])];
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(1), None]);
    assert!(skins.owners[0].lod_levels.contains_key(&1));
    assert_eq!(fresh, 0);
}

#[test]
fn skinned_lod_source_mismatch_is_rejected() {
    let (device, _queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let raw = include_bytes!("../../../voxy_render/examples/assets/fox/Fox.glb");
    let fox = Arc::new(ModelAsset::parse_animated(raw, &[], Default::default()).unwrap());
    let (_, lod) = test_support::skinned_fixture();
    let key = ("fox".to_owned(), None);
    let models = BTreeMap::from([(
        key.clone(),
        UploadedModel {
            animated: Some(fox),
            animated_textures: vec![],
            parts: vec![],
            skinned_lod: Some(lod),
        },
    )]);
    let mut graph = SceneGraph::new(1);
    let owner = graph.spawn(None, Default::default()).unwrap();
    let transform = || renderer.create_transform(&device, Mat4::IDENTITY).unwrap();
    let slots = vec![DrawSlot {
        owner,
        asset: key,
        transforms: Vec::new(),
        secondary: Vec::new(),
        animation_transform: transform().into(),
        animation_secondary: transform().into(),
    }];
    let error = Skins::upload(&renderer, &slots, &models, BUDGET, Backend::Cpu)
        .err()
        .expect("mismatched skinned LOD source must be rejected");
    assert!(error.contains("skeletal LOD source differs"), "{error}");
}

#[test]
fn cpu_skinned_lod_tracks_current_animation_frame_pose() {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let mut fixture = SkinnedFixture::new(&device, &renderer, 1);
    fixture.enable_animation();
    fixture.advance_to(0.25).unwrap();
    let mut skins = Skins::upload(
        &renderer,
        &fixture.slots,
        &fixture.models,
        BUDGET,
        Backend::Cpu,
    )
    .unwrap();
    let worlds = vec![Some(Mat4::IDENTITY)];
    let views = vec![(PRIMARY_VIEW, camera_at(1000., 0.1), [960, 540])];
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    let first = skins.owners[0].current.pose.clone().unwrap();
    assert_eq!(
        skins.owners[0].prepared_lod.as_ref().unwrap().joints(),
        first.skin_matrices.as_slice()
    );
    assert_eq!(skins.owners[0].lod_history, [Some(1), None]);

    fixture.advance_to(0.75).unwrap();
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    skins
        .select_lod(&renderer, &device, &worlds, &views)
        .unwrap();
    let second = skins.owners[0].current.pose.clone().unwrap();
    assert_ne!(first.skin_matrices, second.skin_matrices);
    assert_eq!(
        skins.owners[0].prepared_lod.as_ref().unwrap().joints(),
        second.skin_matrices.as_slice()
    );
    assert_eq!(skins.owners[0].lod_history, [Some(1), None]);
    assert!(skins.owners[0].lod_levels.contains_key(&1));
}

#[test]
fn cpu_morph_skinned_lod_uses_weighted_geometry_and_falls_back_out_of_bounds() {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let mut fixture = SkinnedFixture::new_morph(&device, &renderer, 1, 0.5, 1.0);
    fixture.enable_animation();
    fixture.advance_to(0.25).unwrap();
    let mut skins = Skins::upload(
        &renderer,
        &fixture.slots,
        &fixture.models,
        BUDGET,
        Backend::Cpu,
    )
    .unwrap();
    let worlds = vec![Some(Mat4::IDENTITY)];
    let far = vec![(PRIMARY_VIEW, camera_at(1000., 0.1), [960, 540])];
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    skins.select_lod(&renderer, &device, &worlds, &far).unwrap();
    {
        let owner = &skins.owners[0];
        assert_eq!(owner.lod_history, [Some(1), None]);
        assert!(owner.lod_levels.contains_key(&1));
        let prepared = owner.prepared_lod.as_ref().unwrap();
        assert_eq!(prepared.weights(), &[0.5]);
        // Vertex 3 is [0,1,0] with a target delta equal to its position; at
        // weight 0.5 its local position is [0,1.5,0], then root translation at
        // t=0.25 adds 0.25 on Y.
        assert_eq!(prepared.positions()[3], [0.0, 1.75, 0.0]);
        assert_eq!(
            skins
                .geometry_for_view(0, 0, PRIMARY_VIEW)
                .unwrap()
                .index_count(),
            3
        );
    }
    // A near view falls back to base geometry and does not keep the coarse level.
    let near = vec![(PRIMARY_VIEW, camera_at(1.0, 0.1), [960, 540])];
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    skins
        .select_lod(&renderer, &device, &worlds, &near)
        .unwrap();
    assert_eq!(skins.owners[0].lod_history, [Some(0), None]);
    assert!(skins.owners[0].lod_levels.is_empty());
    assert_eq!(
        skins
            .geometry_for_view(0, 0, PRIMARY_VIEW)
            .unwrap()
            .index_count(),
        6
    );

    // A certificate whose bound does not cover the current weights never
    // publishes a proven level: the owner renders exact base geometry instead.
    let mut tight = SkinnedFixture::new_morph(&device, &renderer, 1, 0.5, 0.25);
    tight.enable_animation();
    tight.advance_to(0.25).unwrap();
    let mut skins =
        Skins::upload(&renderer, &tight.slots, &tight.models, BUDGET, Backend::Cpu).unwrap();
    skins
        .prepare(&renderer, &device, &queue, tight.scene(), &mut None)
        .unwrap();
    skins.select_lod(&renderer, &device, &worlds, &far).unwrap();
    let owner = &skins.owners[0];
    assert_eq!(owner.lod_history, [Some(0), None]);
    assert!(owner.prepared_lod.is_none());
    assert!(owner.lod_levels.is_empty());
    assert_eq!(
        skins
            .geometry_for_view(0, 0, PRIMARY_VIEW)
            .unwrap()
            .index_count(),
        6
    );
}

#[test]
fn morph_skinned_lod_source_mismatch_is_rejected() {
    let (device, _queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let mut graph = SceneGraph::new(1);
    let owner = graph.spawn(None, Default::default()).unwrap();
    let transform = || renderer.create_transform(&device, Mat4::IDENTITY).unwrap();
    let key = ("skinned".to_owned(), None);
    let slots = vec![DrawSlot {
        owner,
        asset: key.clone(),
        transforms: Vec::new(),
        secondary: Vec::new(),
        animation_transform: transform().into(),
        animation_secondary: transform().into(),
    }];
    // A morph model bound to a static LOD source.
    let glb = test_support::skinned_glb_with_morph_weight(0.5);
    let (morph_model, _) = test_support::morph_skinned_fixture(&glb, 1.0);
    let (_, plain_lod) = test_support::skinned_fixture();
    let models = BTreeMap::from([(
        key.clone(),
        UploadedModel {
            animated: Some(morph_model),
            animated_textures: vec![],
            parts: vec![],
            skinned_lod: Some(plain_lod),
        },
    )]);
    let error = Skins::upload(&renderer, &slots, &models, BUDGET, Backend::Cpu)
        .err()
        .expect("morph model with non-morph LOD source must be rejected");
    assert!(error.contains("morph source differs"), "{error}");

    // A non-morph model bound to a morph LOD source.
    let plain_glb = test_support::skinned_glb();
    let plain_model =
        Arc::new(ModelAsset::parse_animated(&plain_glb, &[], Default::default()).unwrap());
    let (_, morph_lod) = test_support::morph_skinned_fixture(&glb, 1.0);
    let models = BTreeMap::from([(
        key,
        UploadedModel {
            animated: Some(plain_model),
            animated_textures: vec![],
            parts: vec![],
            skinned_lod: Some(morph_lod),
        },
    )]);
    let error = Skins::upload(&renderer, &slots, &models, BUDGET, Backend::Cpu)
        .err()
        .expect("non-morph model with morph LOD source must be rejected");
    assert!(error.contains("morph source differs"), "{error}");
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voxy-player-skinned-lod-{name}-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write_skinned_project(root: &Path) {
    write_skinned_project_files(
        root,
        test_support::skinned_glb(),
        test_support::skinned_archive(),
    );
}

fn write_morph_project(root: &Path) {
    let glb = test_support::skinned_glb_with_morph_weight(0.5);
    let archive = test_support::skinned_morph_archive_for(&glb, 1.0);
    write_skinned_project_files(root, glb, archive);
}

fn write_tight_morph_project(root: &Path) {
    let glb = test_support::skinned_glb_with_morph_weight(0.5);
    let archive = test_support::skinned_morph_archive_for(&glb, 0.25);
    write_skinned_project_files(root, glb, archive);
}

#[expect(
    clippy::too_many_lines,
    reason = "one inline project fixture covers skinned model, split cameras and shadow caster"
)]
fn write_skinned_project_files(root: &Path, glb: Vec<u8>, archive: Vec<u8>) {
    std::fs::write(root.join("base.glb"), glb).unwrap();
    std::fs::write(root.join("proof.lod"), archive).unwrap();
    std::fs::write(
        root.join("mesh.vmodel"),
        br#"{"version":1,"base":"base.glb","certificate":"proof.lod"}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("assets.json"),
        br#"{"version":1,"assets":[{"asset":"mesh","source":"mesh.vmodel"}]}"#,
    )
    .unwrap();
    let camera = |distance: f32| {
        serde_json::json!({
            "legacy": false,
            "perspective": true,
            "target": [0.5, 0.5, 0.0],
            "distance": distance,
            "yaw": 0.0,
            "pitch": 0.0
        })
    };
    let object = |id: &str, components: serde_json::Value| {
        serde_json::json!({
            "id": id,
            "parent": null,
            "name": id,
            "active": true,
            "translation": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": components
        })
    };
    let scene = serde_json::json!({
        "version": 1,
        "objects": [
            object(
                "mesh-object",
                serde_json::json!({
                    "editor.model.v1": "mesh",
                    "editor.model-animation.v1": ModelAnimation {
                        clip: Some(0),
                        ..Default::default()
                    },
                    "editor.opaque-shadow-caster.v1": {"enabled": true}
                })
            ),
            object(
                "sun",
                serde_json::json!({
                    "editor.light.v1": {
                        "direction": [-0.5, 0.85, 0.66],
                        "intensity": 1.18
                    },
                    "editor.directional-shadow.v1": {
                        "enabled": true,
                        "center": [0.0, 0.5, 0.0],
                        "extent": [8.0, 8.0, 8.0],
                        "up": [0.0, 1.0, 0.0],
                        "resolution": 256,
                        "bias": 0.0005,
                        "filter": "pcf3x3"
                    }
                })
            ),
            object(
                "primary-camera",
                serde_json::json!({
                    "editor.camera.v1": camera(1000.0),
                    "game.follow-camera.v1": {
                        "target": "mesh-object",
                        "offset": [0.0, 0.0, 0.0],
                        "half_life": 0.1
                    },
                    "game.active-camera.v1": null
                })
            ),
            object(
                "secondary-camera",
                serde_json::json!({
                    "editor.camera.v1": camera(1.0),
                    "game.follow-camera.v1": {
                        "target": "mesh-object",
                        "offset": [0.0, 0.0, 0.0],
                        "half_life": 0.1
                    },
                    "game.secondary-camera.v1": null
                })
            )
        ]
    });
    std::fs::write(
        root.join("main.scene.json"),
        serde_json::to_vec(&scene).unwrap(),
    )
    .unwrap();
    std::fs::write(
        root.join("project.voxy"),
        br#"{"version":1,"name":"SkinnedLod","asset_manifest":"assets.json","startup_scene":"main.scene.json"}"#,
    )
    .unwrap();
}

#[test]
#[ignore = "requires a real GPU adapter"]
fn animated_models_and_programs_survive_a_scene_change_with_identical_frames() {
    for write in [write_skinned_project, write_morph_project] {
        let dir = TempDir::new("scene-change");
        write(&dir.0);
        let registry = build_player_registry().unwrap();
        let project = LoadedPlayerProject::open(&dir.0, &registry).unwrap();
        let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
        let mut target = OffscreenRenderer::create_for_test(&mut runtime, [480, 270]).unwrap();
        let mut decoded = None;
        for _ in 0..3 {
            runtime
                .advance(crate::runtime::FIXED_DT, glam::Vec2::new(480., 270.), None)
                .unwrap();
            let mut fresh = OffscreenRenderer::create_for_test(&mut runtime, [480, 270]).unwrap();
            let before = voxy_render::scene_pipelines_compiled();
            target.submit(&mut runtime, false).unwrap();
            assert_eq!(voxy_render::scene_pipelines_compiled(), before);
            fresh.submit(&mut runtime, false).unwrap();
            let same = target.png().unwrap() == fresh.png().unwrap();
            assert!(same, "reused resources changed the image");

            let gfx = target.graphics();
            assert!(gfx.skins.skinner.is_some(), "expected GPU skinner");
            let model = gfx.models.values().next().unwrap();
            let asset = model.animated.clone().unwrap();
            let texture_count = model.animated_textures.len();
            assert_eq!(texture_count, asset.primitives.len());
            assert!(Arc::ptr_eq(decoded.get_or_insert(asset.clone()), &asset));
            runtime.transition_to_scene("main.scene.json").unwrap();
        }
    }
}

#[test]
#[ignore = "requires a real GPU adapter"]
fn offscreen_skinned_lod_selects_evicts_falls_back_and_recovers() {
    let dir = TempDir::new("offscreen");
    write_skinned_project(&dir.0);
    let registry = build_player_registry().unwrap();
    let project = LoadedPlayerProject::open(&dir.0, &registry).unwrap();
    let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
    runtime
        .advance(crate::runtime::FIXED_DT, glam::Vec2::new(960., 540.), None)
        .unwrap();
    assert!(runtime.animations.serial() > 0);
    let mut target = OffscreenRenderer::create_for_test(&mut runtime, [960, 540]).unwrap();
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        assert!(gfx.skins.skinner.is_some(), "expected GPU skinner");
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(1), Some(0)]);
        assert!(matches!(
            owner.lod_levels.get(&1),
            Some(SkinnedLodGeometry::Gpu(_))
        ));
        assert_eq!(
            gfx.skins
                .geometry_for_view(0, 0, PRIMARY_VIEW)
                .unwrap()
                .index_count(),
            3
        );
        assert_eq!(
            gfx.skins
                .geometry_for_view(0, 0, SECONDARY_VIEW)
                .unwrap()
                .index_count(),
            6
        );
    }
    // A base-only budget evicts the resident coarse level and falls back to base.
    let base_budget = {
        let gfx = target.graphics();
        gfx.skins.resident + gfx.skins.owners[0].current.baked_bytes
    };
    target.graphics_mut().skins.budget = base_budget;
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(0), Some(0)]);
        assert!(owner.lod_levels.is_empty());
        assert_eq!(
            gfx.skins
                .geometry_for_view(0, 0, PRIMARY_VIEW)
                .unwrap()
                .index_count(),
            6
        );
    }
    // Restoring the budget re-admits the far view's GPU level.
    target.graphics_mut().skins.budget = BUDGET;
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(1), Some(0)]);
        assert!(matches!(
            owner.lod_levels.get(&1),
            Some(SkinnedLodGeometry::Gpu(_))
        ));
    }
    // Moving the primary camera near evicts the now-unrequested coarse level.
    runtime.zoom_camera(0.001);
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(0), Some(0)]);
        assert!(owner.lod_levels.is_empty());
        assert_eq!(
            gfx.skins
                .geometry_for_view(0, 0, PRIMARY_VIEW)
                .unwrap()
                .index_count(),
            6
        );
    }
    runtime.zoom_camera(1000.0);
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(1), Some(0)]);
        assert!(owner.lod_levels.contains_key(&1));
    }
    let png = target.png().unwrap();
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
}

#[test]
#[ignore = "requires a real GPU adapter"]
fn offscreen_morph_skinned_lod_selects_evicts_and_falls_back_on_uncertified_weights() {
    let dir = TempDir::new("morph-offscreen");
    write_morph_project(&dir.0);
    let registry = build_player_registry().unwrap();
    let project = LoadedPlayerProject::open(&dir.0, &registry).unwrap();
    let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
    runtime
        .advance(crate::runtime::FIXED_DT, glam::Vec2::new(960., 540.), None)
        .unwrap();
    assert!(runtime.animations.serial() > 0);
    let mut target = OffscreenRenderer::create_for_test(&mut runtime, [960, 540]).unwrap();
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        assert!(gfx.skins.skinner.is_some(), "expected GPU skinner");
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(1), Some(0)]);
        assert!(matches!(
            owner.lod_levels.get(&1),
            Some(SkinnedLodGeometry::Gpu(_))
        ));
        let prepared = owner.prepared_lod.as_ref().unwrap();
        assert_eq!(prepared.weights(), &[0.5]);
        assert_eq!(
            gfx.skins
                .geometry_for_view(0, 0, PRIMARY_VIEW)
                .unwrap()
                .index_count(),
            3
        );
        assert_eq!(
            gfx.skins
                .geometry_for_view(0, 0, SECONDARY_VIEW)
                .unwrap()
                .index_count(),
            6
        );
    }
    // A base-only budget evicts the coarse morph level and falls back to base.
    let base_budget = {
        let gfx = target.graphics();
        gfx.skins.resident + gfx.skins.owners[0].current.baked_bytes
    };
    target.graphics_mut().skins.budget = base_budget;
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(0), Some(0)]);
        assert!(owner.lod_levels.is_empty());
    }
    target.graphics_mut().skins.budget = BUDGET;
    target.submit(&mut runtime, false).unwrap();
    assert_eq!(
        target.graphics().skins.owners[0].lod_history,
        [Some(1), Some(0)]
    );
    runtime.zoom_camera(0.001);
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(0), Some(0)]);
        assert!(owner.lod_levels.is_empty());
    }

    // Weights beyond the certified bound force exact base geometry even far away.
    let tight = TempDir::new("morph-offscreen-tight");
    write_tight_morph_project(&tight.0);
    let registry = build_player_registry().unwrap();
    let project = LoadedPlayerProject::open(&tight.0, &registry).unwrap();
    let mut runtime = StandaloneRuntime::start(registry, project, false).unwrap();
    runtime
        .advance(crate::runtime::FIXED_DT, glam::Vec2::new(960., 540.), None)
        .unwrap();
    let mut target = OffscreenRenderer::create_for_test(&mut runtime, [960, 540]).unwrap();
    target.submit(&mut runtime, false).unwrap();
    {
        let gfx = target.graphics();
        let owner = &gfx.skins.owners[0];
        assert_eq!(owner.lod_history, [Some(0), Some(0)]);
        assert!(owner.prepared_lod.is_none());
        assert!(owner.lod_levels.is_empty());
        assert_eq!(
            gfx.skins
                .geometry_for_view(0, 0, PRIMARY_VIEW)
                .unwrap()
                .index_count(),
            6
        );
    }
}

#[test]
#[ignore = "requires a hardware compute adapter"]
fn two_owners_share_sources_keep_palettes_and_reject_a_late_bad_pose() {
    let (device, queue, renderer) = gpu();
    let mut fixture = Fixture::new(&device, &renderer, 2);
    fixture.advance_to(0.25).unwrap();
    let create =
        |limit, backend| Skins::upload(&renderer, &fixture.slots, &fixture.models, limit, backend);
    let mut skins = create(BUDGET, Backend::Gpu).unwrap();
    assert!(create(skins.resident - 1, Backend::Gpu).is_err());
    let mut cpu = create(0, Backend::Cpu).unwrap();
    assert!(
        cpu.prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
            .is_err()
    );
    let mut fallback = create(BUDGET, Backend::Cpu).unwrap();
    fallback
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    assert!(fallback.geometry(0, 0).is_ok());
    assert!(fallback.owners[0].current.baked_bytes > 0);
    let skin = |i: usize| skins.owners[i].instances[0].as_ref().unwrap();
    assert!(Arc::ptr_eq(&skin(0).source, &skin(1).source));
    assert!(!Arc::ptr_eq(&skin(0).palette, &skin(1).palette));
    let first_palette = skin(0).palette.clone();
    let second = fixture.slots[1].owner;
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    let previous = skins.owners[0].current.pose.clone().unwrap();
    let first = &fixture.slots[0];
    let asset = fixture.models[&first.asset].animated.as_ref().unwrap();
    assert!(Arc::ptr_eq(
        &previous,
        &fixture.animations.frame(first.owner, asset).unwrap()
    ));
    assert!(Arc::ptr_eq(
        &previous,
        fallback.owners[0].current.pose.as_ref().unwrap()
    ));
    assert_ne!(
        previous.skin_matrices,
        skins.owners[1].current.pose.as_ref().unwrap().skin_matrices
    );
    assert!(skins.owners.iter().all(|o| o.current.baked.is_empty()));
    fixture
        .graph
        .component_mut::<ModelAnimation>(second)
        .unwrap()
        .unwrap()
        .clip = Some(500);
    assert!(fixture.advance_to(0.75).is_err());
    // Also fail late during rendering with one stale revision. A failed
    // candidate must leave the first owner's accepted GPU frame intact.
    let previous_key = fixture.stage_stale_revision();
    assert!(
        skins
            .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
            .is_err()
    );
    assert!(Arc::ptr_eq(
        &previous,
        skins.owners[0].current.pose.as_ref().unwrap()
    ));
    fixture.slots[1].asset = previous_key;
    fixture.graph.set_active(second, false).unwrap();
    fixture.advance_to(0.75).unwrap();
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    assert!(skins.geometry(1, 0).is_err());
    assert_ne!(
        previous.skin_matrices,
        skins.owners[0].current.pose.as_ref().unwrap().skin_matrices
    );
    assert!(Arc::ptr_eq(
        &first_palette,
        &skins.owners[0].instances[0].as_ref().unwrap().palette
    ));
    fixture
        .graph
        .component_mut::<ModelAnimation>(second)
        .unwrap()
        .unwrap()
        .clip = Some(2);
    fixture.graph.set_active(second, true).unwrap();
    fixture.advance_to(1.).unwrap();
    skins
        .prepare(&renderer, &device, &queue, fixture.scene(), &mut None)
        .unwrap();
    assert!(skins.geometry(1, 0).is_ok());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
}
