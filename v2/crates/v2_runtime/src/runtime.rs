use crate::{EngineContext, InputState};
use v2_audio::{AudioEngine, sync_audio_world};
use v2_ecs::{TypeRegistry, World};
use v2_math::Aabb;
use v2_physics::step_physics;
use v2_render::{FrameStats, RenderCamera, WorldRenderer};
use v2_ui::UiDrawList;
use v2_world::VoxelWorld;

/// Strict DAG extension trait implemented by every game crate (no dependency on `v2_editor`!).
pub trait GamePlugin {
    fn name(&self) -> &'static str;
    fn register_types(&mut self, _types: &mut TypeRegistry) {}
    fn setup_world(&mut self, world: &mut World, voxels: &mut VoxelWorld);
    fn fixed_update(
        &mut self,
        _world: &mut World,
        _voxels: &mut VoxelWorld,
        _input: &InputState,
        _dt: f32,
    ) {
    }
    fn draw_hud(
        &mut self,
        _world: &World,
        _voxels: &VoxelWorld,
        _stats: FrameStats,
        _width: u32,
        _height: u32,
        _ui: &mut UiDrawList,
    ) {
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FixedClock {
    pub fixed_dt: f32,
    accumulator: f32,
    pub ticks: u64,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self {
            fixed_dt: 1.0 / 60.0,
            accumulator: 0.0,
            ticks: 0,
        }
    }
}

impl FixedClock {
    pub fn accumulate(&mut self, frame_dt: f32) -> u32 {
        self.accumulator += frame_dt.clamp(0.0, 0.1);
        let mut steps = 0;
        while self.accumulator >= self.fixed_dt && steps < 5 {
            self.accumulator -= self.fixed_dt;
            steps += 1;
        }
        steps
    }
}

/// Self-contained world + voxel + physics + renderer instance.
#[derive(Debug)]
pub struct EngineRuntime {
    pub world: World,
    pub voxels: VoxelWorld,
    pub renderer: WorldRenderer,
    pub audio: AudioEngine,
    pub input: InputState,
    pub clock: FixedClock,
    pub last_stats: FrameStats,
}

impl EngineRuntime {
    pub fn new(ctx: &EngineContext) -> Result<Self, String> {
        let renderer = WorldRenderer::new(&ctx.gpu)?;
        Ok(Self {
            world: World::new(),
            voxels: VoxelWorld::new(),
            renderer,
            audio: AudioEngine::new_headless(),
            input: InputState::default(),
            clock: FixedClock::default(),
            last_stats: FrameStats::default(),
        })
    }

    pub fn step(&mut self, plugin: &mut dyn GamePlugin, dt: f32) {
        self.world.advance_tick();
        plugin.fixed_update(&mut self.world, &mut self.voxels, &self.input, dt);
        step_physics(&mut self.world, &self.voxels, dt);
        if let Ok(mut mixer) = self.audio.mixer.try_lock() {
            sync_audio_world(&mut self.world, &mut mixer);
        }
        self.clock.ticks += 1;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_to_target(
        &mut self,
        ctx: &EngineContext,
        target_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        camera_override: Option<RenderCamera>,
        selected_aabb: Option<Aabb>,
    ) -> FrameStats {
        let stats = self.renderer.render_scene(
            &ctx.gpu,
            &ctx.meshes,
            &self.world,
            &self.voxels,
            target_view,
            width,
            height,
            format,
            camera_override,
            selected_aabb,
        );
        self.last_stats = stats;
        stats
    }
}
