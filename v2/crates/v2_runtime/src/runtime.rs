use crate::{EngineContext, InputState};
use std::collections::HashMap;
use std::sync::Arc;
use v2_assets::AudioClip;
use v2_audio::{AudioEngine, AudioSource, PlaySoundEvent, is_builtin_clip, sync_audio_world};
use v2_ecs::{
    BlockEdit, EditTarget, Entity, MeshRenderer, TypeRegistry, World, WorldSnapshot,
    restore_snapshot,
};
use v2_physics::{CollisionMesh, MeshCollider, Physics};
use v2_render::{FrameStats, Outline, RenderCamera, WorldRenderer};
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
    /// Every clip asset already handed to this runtime's mixer.
    mixer_clips: HashMap<String, Arc<AudioClip>>,
}

impl EditTarget for EngineRuntime {
    fn world(&mut self) -> &mut World {
        &mut self.world
    }

    fn swap_block(&mut self, edit: BlockEdit) -> Option<u16> {
        Some(self.voxels.set_block(edit.pos, BlockId(edit.block)).0)
    }
}

/// Mesh that a collider takes its triangles from: the named one or, without a name, the one that
/// the object is drawn with.
pub fn collider_mesh<'a>(world: &'a World, entity: Entity, collider: &'a MeshCollider) -> &'a str {
    if !collider.mesh.is_empty() {
        return &collider.mesh;
    }
    let drawn = world.get::<MeshRenderer>(entity);
    drawn.map_or("", |r| &r.mesh)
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
        ctx: &mut EngineContext,
        entities: &WorldSnapshot,
        voxels: VoxelWorld,
    ) -> Result<Self, String> {
        let mut runtime = Self::new(ctx)?;
        restore_snapshot(entities, &mut runtime.world, &ctx.types).map_err(|e| e.to_string())?;
        runtime.voxels = voxels;
        runtime.sync_colliders(ctx);
        Ok(runtime)
    }

    /// Runs the steps that are due after `frame_dt` seconds. A press, a scroll or a mouse motion
    /// reaches exactly one step, also when a frame has none or several of them.
    pub fn advance(&mut self, ctx: &mut EngineContext, plugin: &mut dyn GamePlugin, frame_dt: f32) {
        for _ in 0..self.clock.accumulate(frame_dt) {
            self.step(ctx, plugin, self.clock.fixed_dt);
            self.input.end_step();
        }
    }

    pub fn step(&mut self, ctx: &mut EngineContext, plugin: &mut dyn GamePlugin, dt: f32) {
        self.world.advance_tick();
        plugin.fixed_update(&mut self.world, &mut self.voxels, &self.input, dt);
        self.sync_colliders(ctx);
        self.physics.step(&mut self.world, &self.voxels, dt);
        self.sync_clips(ctx);
        if let Ok(mut mixer) = self.audio.mixer.try_lock() {
            sync_audio_world(&mut self.world, &mut mixer);
        }
        self.clock.ticks += 1;
    }

    /// Gives mesh colliders their geometry. Has to follow any change to them before the next ray
    /// or step.
    pub fn sync_colliders(&mut self, ctx: &mut EngineContext) {
        let mut changes = Vec::new();
        for (entity, collider) in self.world.iter::<MeshCollider>() {
            let key = collider_mesh(&self.world, entity, collider);
            let (mesh, now) = (ctx.solid(key), self.world.get::<CollisionMesh>(entity));
            if mesh.as_ref().map(Arc::as_ptr) != now.map(|now| Arc::as_ptr(&now.0)) {
                changes.push((entity, mesh));
            }
        }
        for (entity, _) in self.world.iter::<CollisionMesh>() {
            if !self.world.has::<MeshCollider>(entity) {
                changes.push((entity, None));
            }
        }
        for (entity, mesh) in changes {
            if let Some(mesh) = mesh {
                self.world.insert(entity, CollisionMesh(mesh));
            } else {
                self.world.remove::<CollisionMesh>(entity);
            }
        }
    }

    /// Loads everything that the world uses. Drawing includes it; a tool that draws nothing calls
    /// it to hear of missing files.
    pub fn sync_assets(&mut self, ctx: &mut EngineContext) {
        let mut last = "";
        for (_, renderer) in self.world.iter::<MeshRenderer>() {
            // Neighbours are often alike, and this runs for every frame and tool call.
            if renderer.mesh != last {
                ctx.ensure_mesh(&renderer.mesh);
                last = &renderer.mesh;
            }
        }
        self.sync_colliders(ctx);
        self.sync_clips(ctx);
    }

    /// Loads sounds referenced by components, including events spawned during this tick.
    fn sync_clips(&mut self, ctx: &mut EngineContext) {
        let sources = self.world.iter::<AudioSource>().map(|(_, s)| &s.clip);
        let events = self.world.iter::<PlaySoundEvent>().map(|(_, e)| &e.clip);
        for key in sources.chain(events).filter(|k| !is_builtin_clip(k)) {
            let known = self.mixer_clips.get(key).map(Arc::as_ptr);
            if let Some(clip) = ctx.clip(key)
                && known != Some(Arc::as_ptr(&clip))
                && let Ok(mut mixer) = self.audio.mixer.lock()
            {
                mixer.register_clip(key.as_str(), clip.clone());
                self.mixer_clips.insert(key.clone(), clip);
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
        outlines: &[Outline],
    ) -> FrameStats {
        self.sync_assets(ctx);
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
            outlines,
        );
        self.last_stats = stats;
        stats
    }
}
