//! Portable starters. Only the listed authored files are linked into the editor.
//! A local cache, save slot or extra file can never enter a generated game.
use super::{ProjectError, publish_project};
use std::path::{Path, PathBuf};

type Source = (&'static str, &'static [u8]);

macro_rules! sources {
    ($dir:literal, $($path:literal),+ $(,)?) => {
        &[$(($path, include_bytes!(concat!("../../../../examples/", $dir, "/", $path)))),+]
    }
}

/// The projects built into the desktop project browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Template {
    SkyRelay,
    RiverRun,
    Atelier,
}

impl Template {
    pub const ALL: [Self; 3] = [Self::SkyRelay, Self::RiverRun, Self::Atelier];

    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::SkyRelay => "sky-relay",
            Self::RiverRun => "river-run",
            Self::Atelier => "atelier",
        }
    }

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::SkyRelay => "Sky Relay",
            Self::RiverRun => "River Run",
            Self::Atelier => "Atelier",
        }
    }

    /// Create an independent, editable project with this template's assets.
    /// # Errors
    /// Rejects an existing directory, invalid name or file publication failure.
    pub fn create(self, directory: &Path, name: &str) -> Result<PathBuf, ProjectError> {
        publish_project(directory, name, self.files())
    }

    fn files(self) -> &'static [Source] {
        match self {
            Self::SkyRelay => sources!(
                "reference-3d-action",
                "LICENSE.md",
                "README.md",
                "assets.json",
                "audio/pulse.wav",
                "fonts/axis.ttf",
                "main.scene.json",
                "models/beacon.obj",
                "models/circuit.glb",
                "models/floor.obj",
                "models/hero.obj",
                "models/hurdle.glb",
                "models/pillar.obj",
                "models/platform.obj",
                "models/prism.glb",
                "models/relay-post.glb",
                "models/relay.glb",
                "models/runner-pad.glb",
                "models/runner.glb",
                "models/scout.glb",
                "models/shuttle.glb",
                "models/skyport.glb",
                "prefabs/obstacle.prefab",
                "victory.scene.json",
            ),
            Self::RiverRun => sources!(
                "reference-voxel-destruction",
                "LICENSE.md",
                "README.md",
                "aftermath.scene.json",
                "assets.json",
                "audio/rumble.wav",
                "fonts/axis.ttf",
                "main.scene.json",
                "models/charge.obj",
                "models/finish.glb",
                "models/keeper-pad.glb",
                "models/keeper.glb",
                "models/parcel.glb",
                "models/planks.glb",
                "models/sandstone.glb",
                "models/sapper.obj",
                "models/slab.obj",
                "models/valley.glb",
                "models/voxel_block.obj",
                "prefabs/voxel_column.prefab",
            ),
            Self::Atelier => sources!(
                "reference-interactive-scene",
                "LICENSE.md",
                "README.md",
                "assets.json",
                "audio/chime.wav",
                "closeup.scene.json",
                "fonts/axis.ttf",
                "main.scene.json",
                "models/gallery.glb",
                "models/lamp.obj",
                "models/pedestal.obj",
                "models/pendant.glb",
                "models/plinth.glb",
                "models/sculpture.obj",
                "models/sculpture.obj.import.json",
                "models/studio_floor.obj",
                "models/trefoil.glb",
            ),
        }
    }
}
