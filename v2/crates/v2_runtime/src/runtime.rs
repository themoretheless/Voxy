use crate::{EngineContext, InputState};
use std::collections::HashMap;
use v2_audio::{AudioEngine, AudioSource, PlaySoundEvent, is_builtin_clip, sync_audio_world};
use v2_ecs::{
    BlockEdit, EditTarget, MeshRenderer, TypeRegistry, World, WorldSnapshot, restore_snapshot,
};
use v2_math::Aabb;
use v2_physics::Physics;
use v2_render::{FrameStats, RenderCamera, WorldRenderer};
use v2_ui::UiDrawList;
use v2_world::{BlockId, VoxelWorld};

/// Strict DAG extension trait implemented by every game crate (no dependency on `v2_editor`!).
pub trait GamePlugin {
    fn name(&self) -> &'static str;
    fn register_types(&mut self, _types: &mut TypeRegistry) {}
    /// Builds the default world when there is no authored scene. It is not called for a world
    /// loaded from a scene or `.pak`, so gameplay state must live in components, not in `self`.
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
    pub physics: Physics,
    pub renderer: WorldRenderer,
    pub audio: AudioEngine,
    pub input: InputState,
    pub clock: FixedClock,
    pub last_stats: FrameStats,
    /// Revision of every clip asset already handed to this runtime's mixer.
    mixer_clips: HashMap<String, u64>,
}

impl EditTarget for EngineRuntime {
    fn world(&mut self) -> &mut World {
        &mut self.world
    }

    fn swap_block(&mut self, edit: BlockEdit) -> Option<u16> {
        Some(self.voxels.set_block(edit.pos, BlockId(edit.block)).0)
    }
}

impl EngineRuntime {
    pub fn new(ctx: &EngineContext) -> Result<Self, String> {
        let renderer = WorldRenderer::new(&ctx.gpu)?;
        Ok(Self {
            world: World::new(),
            voxels: VoxelWorld::new(),
            physics: Physics::default(),
            renderer,
            audio: AudioEngine::new_headless(),
            input: InputState::default(),
            clock: FixedClock::default(),
            last_stats: FrameStats::default(),
            mixer_clips: HashMap::new(),
        })
    }

    /// Builds a runtime from authored data instead of `GamePlugin::setup_world`.
    pub fn from_scene(
        ctx: &EngineContext,
        entities: &WorldSnapshot,
        voxels: VoxelWorld,
    ) -> Result<Self, String> {
        let mut runtime = Self::new(ctx)?;
        restore_snapshot(entities, &mut runtime.world, &ctx.types).map_err(|e| e.to_string())?;
        runtime.voxels = voxels;
        Ok(runtime)
    }

    pub fn step(&mut self, ctx: &mut EngineContext, plugin: &mut dyn GamePlugin, dt: f32) {
        self.world.advance_tick();
        plugin.fixed_update(&mut self.world, &mut self.voxels, &self.input, dt);
        self.physics.step(&mut self.world, &self.voxels, dt);
        self.sync_clips(ctx);
        if let Ok(mut mixer) = self.audio.mixer.try_lock() {
            sync_audio_world(&mut self.world, &mut mixer);
        }
        self.clock.ticks += 1;
    }

    /// Loads sounds referenced by components, including events spawned during this tick.
    fn sync_clips(&mut self, ctx: &mut EngineContext) {
        let sources = self.world.iter::<AudioSource>().map(|(_, s)| &s.clip);
        let events = self.world.iter::<PlaySoundEvent>().map(|(_, e)| &e.clip);
        for key in sources.chain(events).filter(|k| !is_builtin_clip(k)) {
            let Some(revision) = ctx.ensure_clip(key) else {
                continue;
            };
            if self.mixer_clips.get(key) != Some(&revision)
                && let Some(clip) = ctx.clip(key)
                && let Ok(mut mixer) = self.audio.mixer.lock()
            {
                mixer.register_clip(key.as_str(), clip);
                self.mixer_clips.insert(key.clone(), revision);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_to_target(
        &mut self,
        ctx: &mut EngineContext,
        target_view: &wgpu::TextureView,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        camera_override: Option<RenderCamera>,
        selected_aabb: Option<Aabb>,
    ) -> FrameStats {
        for (_, renderer) in self.world.iter::<MeshRenderer>() {
            ctx.ensure_mesh(&renderer.mesh);
        }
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
