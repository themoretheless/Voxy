//! Several scenes in one project, one of which is loaded at a time.

use crate::prefab::Library;
use crate::{EngineContext, EngineRuntime, GamePlugin, SceneDocument};
use v2_ecs::{World, restore_snapshot};
use v2_physics::Physics;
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
        let requests = self.world.iter::<LoadScene>();
        let requests: Vec<_> = requests.map(|(e, r)| (e, r.clone())).collect();
        let mut wanted = None;
        for (entity, request) in requests {
            self.world.remove::<LoadScene>(entity);
            if request.carrier {
                self.world.despawn(entity);
            }
            let name = request.scene.trim();
            wanted = (!name.is_empty()).then(|| name.to_string()).or(wanted);
        }
        let Some(name) = wanted else { return };
        match build(ctx, plugin, &name) {
            Ok((world, voxels)) => {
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
