//! Several scenes in one project, one of which is loaded at a time.

use crate::prefab::Library;
use crate::{EngineContext, EngineRuntime, GamePlugin, SceneDocument};
use v2_ecs::{Entity, Pack, Packer, Unpacker, World, restore_snapshot};
use v2_physics::Physics;
use v2_ui::game::Locale;
use v2_world::VoxelWorld;

/// Name of the scene that a game starts with. The others are files in the asset folder.
pub const MAIN_SCENE: &str = "main";
/// Folder of the other scenes, below the asset folder.
pub const SCENE_DIR: &str = "scenes";
/// What their file names end with.
pub const SCENE_SUFFIX: &str = ".scene.json";

/// Asks for another scene, see `load_scene`. It takes effect at the end of the step.
#[derive(Clone, Debug)]
pub struct LoadScene {
    pub scene: String,
    /// The object exists only for this request.
    pub carrier: bool,
}

/// Something that the game asks of the runtime for the end of the step.
pub(crate) trait Request: Clone + Send + Sync + 'static {
    fn new(name: String, carrier: bool) -> Self;
    /// What it asks for and whether its object exists only for it.
    fn parts(&self) -> (&str, bool);
}

macro_rules! request {
    ($type:ident, $name:ident) => {
        impl crate::scenes::Request for $type {
            fn new($name: String, carrier: bool) -> Self {
                Self { $name, carrier }
            }

            fn parts(&self) -> (&str, bool) {
                (&self.$name, self.carrier)
            }
        }
    };
}
pub(crate) use request;

request!(LoadScene, scene);

/// Requests are no components of a scene, so a save has to have them besides.
pub(crate) fn pack_requests<T: Request>(world: &World, to: &mut Packer) {
    let parts = |(e, r): (Entity, &T)| (e, r.parts().0.to_string(), r.parts().1);
    world.iter().map(parts).collect::<Vec<_>>().pack(to);
}

pub(crate) fn unpack_requests<T: Request>(world: &mut World, from: &mut Unpacker) -> Option<()> {
    let requests: Vec<(Entity, String, bool)> = from.read()?;
    for (entity, name, carrier) in requests {
        if !world.is_alive(entity) {
            return None;
        }
        world.insert(entity, T::new(name, carrier));
    }
    Some(())
}

/// Takes all requests of one kind out of the world.
pub(crate) fn take_requests<T: Request>(world: &mut World) -> Vec<T> {
    let requests: Vec<_> = world.iter::<T>().map(|(e, r)| (e, r.clone())).collect();
    for (entity, request) in &requests {
        world.remove::<T>(*entity);
        if request.parts().1 {
            world.despawn(*entity);
        }
    }
    requests.into_iter().map(|r| r.1).collect()
}

/// Lets the game go on in another scene of the project, or in `MAIN_SCENE`, after this step. The
/// last one to ask wins, and nobody asks with an empty name.
pub fn load_scene(world: &mut World, scene: impl Into<String>) {
    let e = world.spawn();
    let (scene, carrier) = (scene.into(), true);
    world.insert(e, LoadScene { scene, carrier });
}

/// Asset key of a scene other than the first one.
pub fn scene_key(name: &str) -> Result<String, String> {
    let fits = |c: char| c.is_alphanumeric() || "-_. ".contains(c);
    if name.starts_with('.') || name.trim() != name || !name.chars().all(fits) || name.is_empty() {
        return Err(format!(
            "a scene name has letters, digits, spaces, `-`, `.` or `_`, not `{name}`"
        ));
    }
    Ok(format!("{SCENE_DIR}/{name}{SCENE_SUFFIX}"))
}

/// Builds a scene without touching the one that is running.
fn build(
    ctx: &EngineContext,
    plugin: &mut dyn GamePlugin,
    name: &str,
) -> Result<(World, VoxelWorld), String> {
    let mut world = World::new();
    let read;
    let scene = match ctx.scenes.get(name) {
        Some(scene) => scene,
        None if name == MAIN_SCENE => {
            let mut voxels = VoxelWorld::new();
            plugin.setup_world(&mut world, &mut voxels);
            return Ok((world, voxels));
        }
        None => {
            let text = ctx.read_text(&scene_key(name)?)?;
            let mut library = Library::default();
            read = SceneDocument::open(&text, &mut library, &ctx.types, &|k| ctx.read_text(k))?;
            &read
        }
    };
    let voxels = scene.voxels.clone().ok_or("the scene has no voxels")?;
    restore_snapshot(&scene.entities, &mut world, &ctx.types).map_err(|e| e.to_string())?;
    Ok((world, voxels))
}

impl EngineRuntime {
    /// Does what the last `LoadScene` of the step asks for. When the scene cannot be loaded, the
    /// game goes on in the old one.
    pub(crate) fn change_scene(&mut self, ctx: &mut EngineContext, plugin: &mut dyn GamePlugin) {
        let requests = take_requests::<LoadScene>(&mut self.world);
        let mut names = requests.iter().map(|r| r.scene.trim());
        let Some(name) = names.rfind(|name| !name.is_empty()) else {
            return;
        };
        let name = name.to_string();
        match build(ctx, plugin, &name) {
            Ok((world, voxels)) => {
                let before = Locale::of(&self.world).map(|l| l.language.clone());
                (self.world, self.voxels) = (world, voxels);
                self.physics = Physics::default();
                self.renderer.forget_voxels();
                if let Ok(mut mixer) = self.audio.mixer.lock() {
                    mixer.start_over();
                }
                self.problems.clear();
                self.scene = name;
                self.transitions += 1;
                self.start(ctx);
                self.choose_language(ctx, &before.unwrap_or_default());
            }
            Err(e) => self.report(format!("scene `{name}`: {e}")),
        }
    }

    /// Remembers what went wrong in the game and says it once.
    pub(crate) fn report(&mut self, problem: String) {
        if !self.problems.contains(&problem) {
            eprintln!("{problem}");
            self.problems.push(problem);
        }
    }
}
