use crate::carry::Carrier;
use crate::decals::step_decals;
use crate::hearing::Hearing;
use crate::scenes::take_requests;
use crate::skins::sync_skins;
use crate::terrain::Streamer;
use crate::{EngineContext, InputState, LoadGame, MAIN_SCENE, Recorder, SaveGame};
use std::collections::HashMap;
use std::sync::Arc;
use v2_animation::{animate, plant_feet, refresh};
use v2_assets::{EmbeddedFiles, Generator};
use v2_audio::{
    AudioEngine, AudioSource, PlaySoundEvent, Sound, is_builtin_clip, sync_audio_world,
};
use v2_ecs::{
    BlockEdit, Decal, EditTarget, Entity, MeshRenderer, Sprite, Tilemap, TriggerDecal,
    TypeRegistry, World, WorldSnapshot, restore_snapshot, step_sprites,
};
use v2_math::DVec3;
use v2_physics::{CollisionMesh, MeshCollider, Physics, step_switches};
use v2_render::{FrameStats, Outline, RenderCamera, WorldRenderer};
use v2_ui::UiDrawList;
use v2_ui::game::{UiPainter, UiPlayer};
use v2_world::{BlockId, VoxelWorld};

/// Strict DAG extension trait implemented by every game crate (no dependency on `v2_editor`!).
pub trait GamePlugin {
    fn name(&self) -> &'static str;
    fn register_types(&mut self, _types: &mut TypeRegistry) {}
    /// Assets of the default world, for `include_bytes!`. A project can replace each of them with a
    /// file of the same name, and they are packed like all others.
    fn assets(&self) -> EmbeddedFiles {
        &[]
    }
    /// Asset files that the game makes itself. They are packed like those of the asset folder; a
    /// file there with the same name replaces them.
    fn generated_assets(&self) -> Vec<(&'static str, Generator)> {
        Vec::new()
    }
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

v2_ecs::pack!(FixedClock {
    fixed_dt,
    accumulator,
    ticks
});

impl FixedClock {
    /// Whether it can run.
    pub(crate) fn is_sound(&self) -> bool {
        self.fixed_dt > 0.0 && self.fixed_dt < 1.0 && self.accumulator.abs() < 1.0
    }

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
    /// Name of the running scene.
    pub scene: String,
    /// How often another scene took the place of the running one.
    pub transitions: u64,
    pub(crate) carrier: Carrier,
    pub(crate) problems: Vec<String>,
    /// Every clip asset already handed to this runtime's mixer.
    pub(crate) mixer_clips: HashMap<String, Sound>,
    pub(crate) hearing: Hearing,
    pub(crate) terrain: Streamer,
    /// Where a tool looks at the world. Terrain is loaded there and not around its viewer.
    pub viewer: Option<DVec3>,
    /// Who uses the interface of the world and who draws it.
    pub(crate) player: UiPlayer,
    pub(crate) painter: UiPainter,
    /// Writes down what the player does.
    pub recorder: Option<Recorder>,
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

pub(crate) fn sync_colliders(world: &mut World, ctx: &mut EngineContext) {
    let mut changes = Vec::new();
    for (entity, collider) in world.iter::<MeshCollider>() {
        let key = collider_mesh(world, entity, collider);
        let (mesh, now) = (ctx.solid(key), world.get::<CollisionMesh>(entity));
        if mesh.as_ref().map(Arc::as_ptr) != now.map(|now| Arc::as_ptr(&now.0)) {
            changes.push((entity, mesh));
        }
    }
    for (entity, _) in world.iter::<CollisionMesh>() {
        if !world.has::<MeshCollider>(entity) {
            changes.push((entity, None));
        }
    }
    for (entity, mesh) in changes {
        if let Some(mesh) = mesh {
            world.insert(entity, CollisionMesh(mesh));
        } else {
            world.remove::<CollisionMesh>(entity);
        }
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
            scene: MAIN_SCENE.into(),
            transitions: 0,
            carrier: Carrier::default(),
            problems: Vec::new(),
            mixer_clips: HashMap::new(),
            hearing: Hearing::default(),
            terrain: Streamer::default(),
            viewer: None,
            player: UiPlayer::default(),
            painter: UiPainter::default(),
            recorder: None,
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
        runtime.start(ctx);
        Ok(runtime)
    }

    /// Has to follow when the world was filled or replaced as a whole.
    pub fn start(&mut self, ctx: &mut EngineContext) {
        self.carrier = Carrier::default();
        self.carrier.learn(&self.world);
        self.hearing = Hearing::default();
        self.player = UiPlayer::default();
        self.input.start_over(&self.world);
        self.sync_derived(ctx);
        self.stop_streaming();
        self.finish_streaming(ctx);
    }

    /// The last thing that went wrong in the game, for display in tools.
    pub fn problem(&self) -> Option<&str> {
        self.problems.last().map(String::as_str)
    }

    /// Runs the steps that are due after `frame_dt` seconds. A press, a scroll or a mouse motion
    /// reaches exactly one step, also when a frame has none or several of them. The time stands
    /// still while the player changes keys.
    pub fn advance(&mut self, ctx: &mut EngineContext, plugin: &mut dyn GamePlugin, frame_dt: f32) {
        if self.input.panel_open() {
            return;
        }
        for _ in 0..self.clock.accumulate(frame_dt) {
            self.step(ctx, plugin, self.clock.fixed_dt);
            self.input.end_step();
        }
    }

    /// One step of the game. Whatever it moves takes along what hangs on it. A scene that it asks
    /// for is there when the step is over.
    pub fn step(&mut self, ctx: &mut EngineContext, plugin: &mut dyn GamePlugin, dt: f32) {
        match &mut self.recorder {
            Some(recorder) => recorder.note(&mut self.input),
            None => self.input.log = None,
        }
        self.carrier.learn(&self.world);
        self.world.advance_tick();
        self.stream(ctx, false);
        self.input.sync_actions(&self.world);
        self.step_ui();
        plugin.fixed_update(&mut self.world, &mut self.voxels, &self.input, dt);
        self.world.sync_active();
        for problem in step_switches(&mut self.world) {
            self.report(problem);
        }
        self.carrier.carry(&mut self.world);
        self.sync_colliders(ctx);
        let mut problems = sync_skins(&mut self.world, ctx);
        problems.extend(animate(&mut self.world, dt));
        self.physics.step(&mut self.world, &self.voxels, dt);
        step_sprites(&mut self.world, dt);
        step_decals(&mut self.world, dt);
        self.edit_by_zones();
        self.voxels.relight();
        self.carrier.carry(&mut self.world);
        problems.extend(plant_feet(&mut self.world, &self.voxels));
        problems.into_iter().for_each(|p| self.report(p));
        self.sync_clips(ctx);
        self.hearing.update(&mut self.world, &self.voxels);
        if let Ok(mut mixer) = self.audio.mixer.lock() {
            mixer.step_seconds = dt;
            sync_audio_world(&mut self.world, &mut mixer);
        }
        self.clock.ticks += 1;
        // They would be gone with the scene.
        let saves = take_requests::<SaveGame>(&mut self.world);
        let loads = take_requests::<LoadGame>(&mut self.world);
        self.change_scene(ctx, plugin);
        self.serve(ctx, saves, loads);
    }

    /// Brings everything up to date that is derived from the components: what is switched off and
    /// the geometry of colliders. Has to follow any change made outside of a step.
    pub fn sync_derived(&mut self, ctx: &mut EngineContext) {
        self.world.sync_active();
        self.sync_colliders(ctx);
    }

    /// Gives mesh colliders their geometry. Has to follow any change to them before the next ray
    /// or step.
    pub fn sync_colliders(&mut self, ctx: &mut EngineContext) {
        sync_colliders(&mut self.world, ctx);
    }

    /// Loads everything that the world uses. Drawing includes it; a tool that draws nothing calls
    /// it to hear of missing files.
    pub fn sync_assets(&mut self, ctx: &mut EngineContext) {
        let mut last = ("", "");
        for (_, renderer) in self.world.iter::<MeshRenderer>() {
            // Neighbours are often alike, and this runs for every frame and tool call.
            if renderer.mesh != last.0 {
                ctx.ensure_mesh(&renderer.mesh);
            }
            if renderer.texture != last.1 {
                ctx.ensure_texture(&renderer.texture);
            }
            last = (&renderer.mesh, &renderer.texture);
        }
        let sprites = self.world.iter::<Sprite>().map(|(_, s)| &s.texture);
        let maps = self.world.iter::<Tilemap>().map(|(_, m)| &m.texture);
        let marks = self.world.iter::<Decal>().map(|(_, d)| &d.texture);
        let templates = self.world.iter::<TriggerDecal>();
        let templates = templates.map(|(_, d)| &d.texture);
        for texture in sprites.chain(maps).chain(marks).chain(templates) {
            if texture != last.1 {
                ctx.ensure_texture(texture);
            }
            last.1 = texture;
        }
        self.sync_derived(ctx);
        // A step tells what is wrong with them.
        sync_skins(&mut self.world, ctx);
        refresh(&mut self.world);
        self.sync_clips(ctx);
        ctx.sync_ui(&self.world);
    }

    /// Loads sounds referenced by components, including events spawned during this tick.
    fn sync_clips(&mut self, ctx: &mut EngineContext) {
        let sources = self.world.iter::<AudioSource>();
        let sources = sources.map(|(_, s)| (&s.clip, s.stream));
        let events = self.world.iter::<PlaySoundEvent>();
        let events = events.map(|(_, e)| (&e.clip, false));
        for (key, stream) in sources.chain(events).filter(|(k, _)| !is_builtin_clip(k)) {
            let known = self.mixer_clips.get(key);
            if let Some(clip) = ctx.clip(key, stream)
                && !known.is_some_and(|known| known.is_same(&clip))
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
        self.voxels.relight();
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
