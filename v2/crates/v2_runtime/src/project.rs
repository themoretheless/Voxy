use crate::{EngineContext, EngineRuntime, GamePlugin, MAIN_SCENE, SceneDocument};
use std::path::PathBuf;
use v2_assets::{PakReader, PakSource};

/// Scene file name, both in a project folder and inside a `.pak`.
pub const SCENE_FILE: &str = "scene.v2.json";
/// Folder with models, pictures and sounds; components reference assets relative to it.
pub const ASSET_DIR: &str = "assets";
/// Default archive name. A player next to a file with this name runs it.
pub const PAK_FILE: &str = "game.v2.pak";

/// Where a player takes its starting world from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GameSource {
    /// `GamePlugin::setup_world` builds the world.
    Code,
    /// The scene and assets authored in the editor; `setup_world` is not called.
    Pak(PathBuf),
}

/// Registers the game's types and builds a runtime from `source`.
/// A damaged or incomplete archive is an error, never a silent fallback to the code world.
pub fn load_game(
    ctx: &mut EngineContext,
    plugin: &mut dyn GamePlugin,
    source: &GameSource,
) -> Result<EngineRuntime, String> {
    ctx.register_game(plugin);
    let path = match source {
        GameSource::Code => {
            let mut runtime = EngineRuntime::new(ctx)?;
            plugin.setup_world(&mut runtime.world, &mut runtime.voxels);
            runtime.start(ctx);
            runtime.choose_language(ctx, "");
            return Ok(runtime);
        }
        GameSource::Pak(path) => path,
    };
    let mut load = || {
        let reader = PakReader::open(path)?;
        reader.verify()?;
        let scene = String::from_utf8(reader.read(SCENE_FILE)?).map_err(|e| e.to_string())?;
        let scene = SceneDocument::from_json(&scene)?;
        let voxels = scene.voxels.clone();
        let voxels = voxels.ok_or("scene has no voxels; pack the project again")?;
        ctx.game.version = format!("{:08x}", reader.fingerprint());
        ctx.set_asset_source(Box::new(PakSource::with_prefix(
            reader,
            format!("{ASSET_DIR}/"),
        )));
        let mut runtime = EngineRuntime::from_scene(ctx, &scene.entities, voxels)?;
        runtime.choose_language(ctx, "");
        // The game may come back to it.
        ctx.scenes.insert(MAIN_SCENE.into(), scene);
        Ok(runtime)
    };
    load().map_err(|e: String| format!("cannot load `{}`: {e}", path.display()))
}
