//! Runtime extraction for the shared HDR scene fog pass. No authoring data or
//! callbacks are needed after the project/scene is loaded.
use super::{
    STANDALONE_MATERIAL_WGSL, SceneCamera, SceneDraw, SceneGeometry, SceneRenderer,
    StandaloneLight, StandaloneRuntime, ViewSetup,
};
use glam::{Mat4, Vec3};
use std::sync::Arc;
use voxy_presentation::{FogScene, active_shadow, casts_shadow, has_lit_receiver};
use voxy_render::{
    RendererError, SceneView, ShadowMap, ShadowSettings,
    scene_fog::{FogFrame, FogSampling, FogTargets, FogTransport, FogView, SceneFogPass},
};
use voxy_scene::{FogVolume, NodeId, SceneGraph};

struct Shadow {
    map: Arc<ShadowMap>,
    transport: FogTransport,
    settings: ShadowSettings,
}

/// Shadows of scenes without fog.
pub(super) struct DirectShadow {
    /// Owns the compiled depth pipeline that every real map shares.
    pub(super) program: ShadowMap,
    pub(super) map: Option<Arc<ShadowMap>>,
}

pub(super) struct State {
    device: wgpu::Device,
    pass: SceneFogPass,
    targets: Vec<Arc<FogTargets>>,
    overlay_depth: wgpu::TextureView,
    shadow: Option<Shadow>,
}

impl State {
    fn release_scene(&mut self) -> Result<(), String> {
        self.targets.clear();
        if self.shadow.take().is_some() {
            pollster::block_on(self.pass.set_lambert_shadow(STANDALONE_MATERIAL_WGSL, None))
                .map_err(|e| e.to_string())?;
        }
        if self.overlay_depth.texture().width() > 1 {
            self.overlay_depth = overlay_depth(&self.device, [1, 1]);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn holds_shadow(&self) -> bool {
        self.shadow.is_some()
    }

    /// Compile every variant a scene can ask for. Later frames only allocate
    /// view-sized targets and bindings.
    pub(super) fn compile(device: &wgpu::Device, renderer: &SceneRenderer) -> Result<Self, String> {
        let mut pass = pollster::block_on(SceneFogPass::new(
            device,
            renderer.color_format(),
            STANDALONE_MATERIAL_WGSL,
        ))
        .map_err(|e| e.to_string())?;
        pollster::block_on(pass.prepare_variants(
            device,
            STANDALONE_MATERIAL_WGSL,
            renderer.supports_msaa4(),
        ))
        .map_err(|e| e.to_string())?;
        Ok(Self {
            device: device.clone(),
            pass,
            targets: Vec::new(),
            overlay_depth: overlay_depth(device, [1, 1]),
            shadow: None,
        })
    }
}

pub(crate) struct Frame<'a> {
    state: &'a State,
    cameras: [Option<SceneCamera>; 2],
    scene: FogScene,
    casters: Vec<(&'a SceneGeometry, Mat4)>,
    frames: Vec<FogFrame>,
}

fn shadow_config(
    scene: &SceneGraph,
    device: &wgpu::Device,
) -> Result<Option<(u32, ShadowSettings)>, String> {
    let Some((camera, direction)) = active_shadow(scene).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let settings = camera.settings(Vec3::from_array(direction))?;
    if camera.resolution > device.limits().max_texture_dimension_2d {
        return Err("shadow resolution exceeds GPU texture capacity".into());
    }
    Ok(Some((camera.resolution, settings)))
}

pub(crate) struct Passes<'a> {
    pub(super) fog: Option<Frame<'a>>,
    pub(super) direct: Option<voxy_render::ShadowPass<'a>>,
    projection: Mat4,
}

impl<'a> Passes<'a> {
    pub(super) fn casts(&self, scene: &SceneGraph, node: NodeId) -> Result<bool, String> {
        Ok(
            (self.direct.is_some() || self.fog.as_ref().is_some_and(|f| f.state.shadow.is_some()))
                && casts_shadow(scene, node).map_err(|e| e.to_string())?,
        )
    }
    pub(super) fn add_caster(
        &mut self,
        geometry: &'a SceneGeometry,
        world: Mat4,
    ) -> Result<(), String> {
        if let Some(pass) = &mut self.direct {
            pass.draws.push(
                pass.map
                    .prepare(geometry, self.projection * world)
                    .map_err(|e| e.to_string())?,
            );
        } else if let Some(frame) = &mut self.fog {
            frame.casters.push((geometry, world));
        }
        Ok(())
    }
}

pub(super) fn prepare<'a>(
    state: &'a mut Option<State>,
    direct: &'a mut DirectShadow,
    device: &wgpu::Device,
    renderer: &mut SceneRenderer,
    runtime: &mut StandaloneRuntime,
    setup: &ViewSetup,
    size: [u32; 2],
) -> Result<Passes<'a>, String> {
    let DirectShadow {
        program: shadow_program,
        map: plain,
    } = direct;
    let fog = prepare_fog(
        state,
        shadow_program,
        device,
        renderer,
        runtime,
        setup,
        size,
    )?;
    let scene = &runtime.project.loaded.graph;
    let config = if fog.is_none() {
        shadow_config(scene, device)?
    } else {
        None
    };
    // Unlit meshes can cast onto other models. They never receive direct
    // light themselves. Fog has its own scattering receiver regardless.
    let config = config.filter(|_| has_lit_receiver(scene));
    let Some((size, settings)) = config else {
        if plain.is_some() {
            pollster::block_on(renderer.set_lambert_shadows(STANDALONE_MATERIAL_WGSL, None))
                .map_err(|e| e.to_string())?;
            *plain = None;
        }
        return Ok(Passes {
            fog,
            direct: None,
            projection: Mat4::IDENTITY,
        });
    };
    let map = if let Some(map) = plain.as_ref().filter(|m| m.texture().width() == size) {
        Arc::clone(map)
    } else {
        Arc::new(
            shadow_program
                .with_size(size, size)
                .map_err(|e| e.to_string())?,
        )
    };
    pollster::block_on(renderer.set_lambert_shadows(
        STANDALONE_MATERIAL_WGSL,
        Some((std::slice::from_ref(&map), settings)),
    ))
    .map_err(|e| e.to_string())?;
    let map = plain.insert(map);
    Ok(Passes {
        fog,
        direct: Some(voxy_render::ShadowPass {
            map,
            draws: Vec::new(),
        }),
        projection: settings.light_from_world,
    })
}

/// Keeps the shadow map of a fogged scene in step with its light.
fn update_shadow(
    pass: &mut SceneFogPass,
    shadow_program: &ShadowMap,
    scene: &SceneGraph,
    device: &wgpu::Device,
    shadow: &mut Option<Shadow>,
) -> Result<(), String> {
    if let Some((size, settings)) = shadow_config(scene, device)? {
        if let Some(current) = shadow.as_mut().filter(|s| s.map.texture().width() == size) {
            current
                .transport
                .update_directional_shadow(&current.map, settings)
                .map_err(|e| e.to_string())?;
            current.settings = settings;
        } else {
            let map = Arc::new(
                shadow_program
                    .with_size(size, size)
                    .map_err(|e| e.to_string())?,
            );
            let transport = pollster::block_on(pass.directional_transport(device, &map, settings))
                .map_err(|e| e.to_string())?;
            *shadow = Some(Shadow {
                map,
                transport,
                settings,
            });
        }
    } else {
        *shadow = None;
    }
    Ok(())
}

fn overlay_depth(device: &wgpu::Device, [w, h]: [u32; 2]) -> wgpu::TextureView {
    super::create_offscreen_tex(
        device,
        w,
        h,
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
        1,
    )
    .create_view(&Default::default())
}

fn prepare_fog<'a>(
    state: &'a mut Option<State>,
    shadow_program: &ShadowMap,
    device: &wgpu::Device,
    renderer: &SceneRenderer,
    runtime: &mut StandaloneRuntime,
    setup: &ViewSetup,
    size: [u32; 2],
) -> Result<Option<Frame<'a>>, String> {
    let scene = &runtime.project.loaded.graph;
    let Some((owner, volume)) = FogVolume::active_single(scene).map_err(|e| e.to_string())? else {
        // Compiling the pass costs several milliseconds inside the frame that
        // returns to a fogged scene. Keep it and release every texture the
        // scene owned. Submitted frames pin the ones they still read.
        if let Some(state) = state {
            state.release_scene()?;
        }
        return Ok(None);
    };
    let world = runtime
        .simulation
        .render_world_cached(scene, &mut runtime.render_worlds, owner)
        .map_err(|e| e.to_string())?;
    let fog = FogScene {
        volume: *volume,
        bounds: volume.world_bounds(world).map_err(|e| e.to_string())?,
        light: StandaloneLight::active(scene).map(|(_, light)| light),
    };
    let sampling = FogSampling {
        msaa4: renderer.supports_msaa4(),
        xray: false,
    };
    let widths = [
        setup.secondary_viewport.map_or(size[0], |v| v[0]),
        setup.secondary_viewport.map_or(0, |v| v[2]),
    ];
    for w in widths.into_iter().filter(|&w| w != 0) {
        voxy_render::scene_fog::validate_volume_view(
            [w, size[1]],
            device.limits().max_storage_buffer_binding_size,
            fog.light.map(|_| volume.samples),
        )
        .map_err(|e| e.to_string())?;
    }
    if state.is_none() {
        *state = Some(State::compile(device, renderer)?);
    }
    let state = state.as_mut().ok_or("missing fog pass")?;
    let depth = state.overlay_depth.texture();
    if [depth.width(), depth.height()] != size {
        state.overlay_depth = overlay_depth(device, size);
    }
    for (i, w) in widths.into_iter().enumerate() {
        if w == 0 {
            state.targets.truncate(i);
            break;
        }
        let extent = [w, size[1]];
        if state
            .targets
            .get(i)
            .is_none_or(|t| t.size() != extent || t.sampling() != sampling)
        {
            let target = pollster::block_on(state.pass.targets(device, extent, sampling))
                .map_err(|e| e.to_string())?;
            state.targets.truncate(i);
            state.targets.push(Arc::new(target));
        }
    }
    update_shadow(
        &mut state.pass,
        shadow_program,
        scene,
        device,
        &mut state.shadow,
    )?;
    pollster::block_on(state.pass.set_lambert_shadow(
        STANDALONE_MATERIAL_WGSL,
        state.shadow.as_ref().map(|s| (&s.map, s.settings)),
    ))
    .map_err(|e| e.to_string())?;
    Ok(Some(Frame {
        state,
        cameras: [Some(setup.primary_camera), setup.secondary_camera],
        scene: fog,
        casters: Vec::new(),
        frames: Vec::new(),
    }))
}

impl Frame<'_> {
    pub(crate) fn encode(
        &mut self,
        timing: Option<voxy_render::FrameTimestamps<'_>>,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        renderer: &SceneRenderer,
        views: &[SceneView<'_>],
        overlays: &[SceneDraw<'_>],
    ) -> Result<(), RendererError> {
        let state = self.state;
        if views.len() != state.targets.len() {
            return Err(RendererError::TemporalConsumer(
                "mismatched fog views".into(),
            ));
        }
        voxy_render::scene_fog::clear_output_timed(encoder, output, &state.overlay_depth, timing);
        if let Some(shadow) = &state.shadow {
            let draws = self
                .casters
                .iter()
                .map(|(geometry, world)| {
                    shadow
                        .map
                        .prepare(geometry, shadow.settings.light_from_world * *world)
                })
                .collect::<Result<Vec<_>, _>>()
                .map_err(RendererError::Scene)?;
            shadow
                .map
                .encode(encoder, &draws)
                .map_err(RendererError::Scene)?;
        }
        for (index, (view, target)) in views.iter().zip(&state.targets).enumerate() {
            let camera = self.cameras[index]
                .ok_or_else(|| RendererError::TemporalConsumer("missing fog camera".into()))?;
            self.frames.push(pollster::block_on(state.pass.encode(
                &state.device,
                encoder,
                output,
                target,
                FogView {
                    region: view.viewport,
                    camera,
                    draws: view.draws,
                    grid: self.scene.grid(),
                    scattering: self.scene.scattering(),
                    shadow_transport: state.shadow.as_ref().map(|s| &s.transport),
                },
            ))?);
        }
        renderer.encode_final_overlays(encoder, output, &state.overlay_depth, overlays, timing);
        Ok(())
    }

    /// Offscreen readback already waits for the submission. A presented frame
    /// may outlive a scene switch or resize, so pin its exact sources until done.
    pub(crate) fn submitted(self, queue: &wgpu::Queue) {
        let held = (
            self.frames,
            self.state.targets.clone(),
            self.state.overlay_depth.clone(),
            self.state.shadow.as_ref().map(|s| Arc::clone(&s.map)),
        );
        queue.on_submitted_work_done(move || drop(held));
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::loader::{StandaloneShadow, StandaloneShadowCaster};
    use crate::render::OffscreenRenderer;
    use std::hash::{Hash as _, Hasher as _};

    pub(in crate::render) const VIEWPORT: [u32; 2] = [480, 270];

    pub(in crate::render) fn project() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/reference-voxel-destruction")
    }

    pub(in crate::render) fn start(root: &std::path::Path) -> StandaloneRuntime {
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(root, &registry).unwrap();
        StandaloneRuntime::start(registry, project, false).unwrap()
    }

    pub(in crate::render) fn cast_shadows(runtime: &mut StandaloneRuntime) {
        let graph = &mut runtime.project.loaded.graph;
        let (sun, _) = graph.active_components::<StandaloneLight>().next().unwrap();
        let camera = StandaloneShadow {
            enabled: true,
            center: [0., 1., 0.],
            extent: [16., 16., 30.],
            up: [0., 0., 1.],
            resolution: 1024,
            bias: 0.002,
            filter: voxy_render::ShadowFilter::Hard,
        };
        graph.insert_component(sun, camera).unwrap();
        let models: Vec<_> = graph.components::<String>().map(|(node, _)| node).collect();
        for node in models {
            graph
                .insert_component(node, StandaloneShadowCaster::default())
                .unwrap();
        }
    }

    pub(in crate::render) fn frame(
        target: &mut OffscreenRenderer,
        runtime: &mut StandaloneRuntime,
    ) -> u64 {
        target.submit(runtime, false).unwrap();
        let mut hash = std::hash::DefaultHasher::new();
        target.png().unwrap().hash(&mut hash);
        hash.finish()
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    fn fog_pass_survives_a_fog_free_scene_with_identical_frames() {
        let mut unshadowed = None;
        for shadows in [false, true] {
            let mut runtime = start(&project());
            if shadows {
                cast_shadows(&mut runtime);
            }
            let mut target = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
            let first = frame(&mut target, &mut runtime);
            assert_eq!(target.graphics().fog.as_ref().unwrap().targets.len(), 1);

            runtime.transition_to_scene("aftermath.scene.json").unwrap();
            if shadows {
                cast_shadows(&mut runtime);
            }
            // Creating a renderer also refreshes the UI snapshot both draw from.
            let mut fresh = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
            let clear = frame(&mut target, &mut runtime);
            let kept = target.graphics().fog.as_ref().unwrap();
            assert!(kept.targets.is_empty(), "fog targets outlived their scene");
            assert_eq!(clear, frame(&mut fresh, &mut runtime), "fog-free frame");
            assert_ne!(clear, first);

            runtime.transition_to_scene("main.scene.json").unwrap();
            if shadows {
                cast_shadows(&mut runtime);
            }
            let mut fresh = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
            let again = frame(&mut target, &mut runtime);
            assert_eq!(again, frame(&mut fresh, &mut runtime), "reused fog pass");
            assert_eq!(again, first, "fogged frame after the round trip");
            assert_ne!(
                unshadowed.replace(first),
                Some(again),
                "shadows had no effect"
            );
        }
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    fn a_moved_light_compiles_nothing_and_matches_a_fresh_renderer() {
        for clear in [false, true] {
            let mut runtime = start(&project());
            if clear {
                runtime.transition_to_scene("aftermath.scene.json").unwrap();
            }
            cast_shadows(&mut runtime);
            // The example is authored unlit, which only fog scattering ignores.
            let graph = &mut runtime.project.loaded.graph;
            let models: Vec<_> = graph.components::<String>().map(|(node, _)| node).collect();
            for node in models {
                graph
                    .insert_component(node, crate::loader::StandaloneMaterial::default())
                    .unwrap();
            }
            let mut target = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
            let mut last = frame(&mut target, &mut runtime);
            for direction in [[0.5, 0.8, 0.3], [-0.6, 0.7, 0.2]] {
                let graph = &mut runtime.project.loaded.graph;
                let (sun, light) = graph.active_components::<StandaloneLight>().next().unwrap();
                let light = StandaloneLight {
                    direction,
                    ..*light
                };
                graph.insert_component(sun, light).unwrap();
                // Creating a renderer also refreshes the UI snapshot both draw from.
                let mut fresh = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
                let before = voxy_render::scene_pipelines_compiled();
                let moved = frame(&mut target, &mut runtime);
                assert_eq!(voxy_render::scene_pipelines_compiled(), before);
                assert_eq!(moved, frame(&mut fresh, &mut runtime), "clear {clear}");
                assert_ne!(moved, last, "the light had no effect, clear {clear}");
                last = moved;
            }
        }
    }
}
