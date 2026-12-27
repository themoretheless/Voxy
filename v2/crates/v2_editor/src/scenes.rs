//! The scenes of a project. One is open at a time.

use crate::pack::check_scene;
use crate::{EditorMode, EditorState};
use std::path::PathBuf;
use v2_ecs::{World, capture_scene_snapshot};
use v2_runtime::prefab::Library;
use v2_runtime::{
    ASSET_DIR, EngineRuntime, GamePlugin, MAIN_SCENE, SCENE_DIR, SCENE_FILE, SCENE_SUFFIX,
    SceneDocument, scene_key,
};
use v2_ui::{Rect, UiContext};
use v2_world::VoxelWorld;

impl EditorState {
    pub(crate) fn scene_file(&self, name: &str) -> Result<PathBuf, String> {
        Ok(match name {
            MAIN_SCENE => self.project_dir.join(SCENE_FILE),
            _ => self.project_dir.join(ASSET_DIR).join(scene_key(name)?),
        })
    }

    /// The scene that the game starts with, then all others. The open one may have no file yet.
    pub fn scene_names(&self) -> Vec<String> {
        let dir = std::fs::read_dir(self.project_dir.join(ASSET_DIR).join(SCENE_DIR));
        let names = dir.into_iter().flatten().flatten();
        let names = names.filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let name = name.strip_suffix(SCENE_SUFFIX)?;
            scene_key(name).is_ok().then(|| name.to_string())
        });
        let mut names: Vec<String> = names.chain([self.scene.clone()]).collect();
        names.retain(|name| name != MAIN_SCENE);
        names.sort();
        names.dedup();
        names.insert(0, MAIN_SCENE.into());
        names
    }

    /// Opens another scene in place of the edited one. Unsaved changes are lost.
    pub fn open_scene(&mut self, plugin: &mut dyn GamePlugin, name: &str) -> Result<(), String> {
        let path = self.scene_file(name)?;
        let last = std::mem::replace(&mut self.scene, name.to_string());
        let done = if name == MAIN_SCENE && !path.is_file() {
            self.build_scene(plugin)
        } else {
            self.load_scene(&path)
        };
        if done.is_err() {
            self.scene = last;
        }
        done
    }

    /// The first scene as the game makes it.
    fn build_scene(&mut self, plugin: &mut dyn GamePlugin) -> Result<(), String> {
        let (mut world, mut voxels) = (World::new(), VoxelWorld::new());
        plugin.setup_world(&mut world, &mut voxels);
        let scene = capture_scene_snapshot(&world, &self.ctx.types);
        let runtime = EngineRuntime::from_scene(&mut self.ctx, &scene, voxels)?;
        self.show(runtime, Library::default());
        self.last_status = "The scene is the one that the game builds".into();
        Ok(())
    }

    /// Name of the scene on the screen. A running game may have gone to another one.
    pub(crate) fn shown_scene(&self) -> &str {
        let play = self.play_runtime.as_ref();
        play.map_or(&self.scene, |play| &play.scene)
    }

    /// Starts an empty scene. It gets its file when it is saved.
    pub fn new_scene(&mut self) -> Result<(), String> {
        let names = self.scene_names();
        let mut free = (2..).map(|n| format!("scene {n}"));
        let name = free.find(|name| !names.contains(name)).unwrap_or_default();
        let runtime = EngineRuntime::new(&self.ctx)?;
        self.show(runtime, Library::default());
        self.dirty = true;
        self.last_status = format!("New scene `{name}`");
        self.scene = name;
        Ok(())
    }

    /// Saves the edited scene under another name, under which it stays open.
    pub fn save_scene_as(&mut self, name: &str) -> Result<PathBuf, String> {
        let path = self.scene_file(name)?;
        if name != self.scene && path.exists() {
            return Err(format!(
                "scene `{name}` exists already: open it to change it"
            ));
        }
        self.save_scene(&path)?;
        self.scene = name.to_string();
        self.dirty = false;
        Ok(path)
    }

    /// Edits another world from now on, with nothing to undo.
    pub(crate) fn show(&mut self, runtime: EngineRuntime, library: Library) {
        self.edit_runtime = runtime;
        self.library = library;
        self.dirty = false;
        self.bus.clear();
        self.stroke = None;
        // The new scene may have another object under the same handle.
        self.select(None);
        self.select(self.edit_runtime.world.entities().into_iter().next());
    }

    fn edited_scene(&self) -> SceneDocument {
        let EngineRuntime { world, voxels, .. } = &self.edit_runtime;
        SceneDocument::capture(world, voxels, &self.ctx.types)
    }

    /// A scene without links: the edited one as it is, others from their files. `None` for the
    /// first scene of a project in which it has no file.
    fn flat_scene(&self, name: &str) -> Result<Option<SceneDocument>, String> {
        if name == self.scene {
            return Ok(Some(self.edited_scene()));
        }
        let path = self.scene_file(name)?;
        if name == MAIN_SCENE && !path.is_file() {
            return Ok(None);
        }
        let read = |key: &str| self.ctx.read_text(key);
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string());
        let scene = text.and_then(|text| {
            SceneDocument::open(&text, &mut Library::default(), &self.ctx.types, &read)
        });
        let scene = scene.map_err(|e| format!("scene `{name}`: {e}"))?;
        Ok(Some(scene))
    }

    /// Lets a game that is started now come back to the edited scene and to the first one. It
    /// reads the others from their files.
    pub(crate) fn offer_scenes(&mut self) -> Result<(), String> {
        let first = self.flat_scene(MAIN_SCENE)?;
        let scenes = [
            (MAIN_SCENE.to_string(), first),
            (self.scene.clone(), Some(self.edited_scene())),
        ];
        let scenes = scenes.into_iter().filter_map(|(name, s)| Some((name, s?)));
        self.ctx.scenes = scenes.collect();
        Ok(())
    }

    /// All scenes of the project, ready for a player and checked.
    pub(crate) fn scenes_to_pack(&self) -> Result<Vec<(String, SceneDocument)>, String> {
        let mut out = Vec::new();
        for name in self.scene_names() {
            let scene = self.flat_scene(&name)?;
            let scene = scene.ok_or("save the first scene of the project before packing")?;
            check_scene(&scene, &self.ctx.types).map_err(|e| format!("scene `{name}`: {e}"))?;
            out.push((name, scene));
        }
        Ok(out)
    }

    /// Handles of the last scene mean nothing after the running game has gone to another one.
    pub(crate) fn follow_scene(&mut self) {
        let Some(play) = &self.play_runtime else {
            return;
        };
        if play.transitions != self.seen_transitions {
            self.seen_transitions = play.transitions;
            self.play_bus.clear();
            self.select(None);
        }
    }

    /// Scenes to choose from, below the button. Returns the area that it takes.
    pub(crate) fn draw_scene_menu(
        &mut self,
        ui: &mut UiContext,
        plugin: &mut dyn GamePlugin,
        (right, y): (f32, f32),
        just_opened: bool,
    ) -> Rect {
        let names = self.scene_names();
        let x = right - 180.0;
        let area = Rect::new(x, y, 180.0, 27.0 * (names.len() + 1) as f32 + 5.0);
        ui.draw.rect(
            area.x,
            area.y,
            area.w,
            area.h,
            v2_math::Color::hex(0x161B22),
        );
        let row = |i: usize| Rect::new(x + 4.0, y + 4.0 + 27.0 * i as f32, 172.0, 24.0);
        let mut wanted = None;
        for (i, name) in names.iter().enumerate() {
            let color = if *name == self.scene {
                0x1F4B43
            } else {
                0x212832
            };
            if ui.button_at(row(i), name, v2_math::Color::hex(color)) {
                wanted = Some(Some(name.as_str()));
            }
        }
        if ui.button_at(row(names.len()), "New", v2_math::Color::hex(0x3B4657)) {
            wanted = Some(None);
        }
        let Some(wanted) = wanted.filter(|_| !just_opened) else {
            return area;
        };
        if self.mode != EditorMode::Edit {
            self.last_status = "Stop the game first".into();
        } else if self.dirty && !self.discard {
            self.discard = true;
            self.last_status = "The scene has unsaved changes. Click again to lose them".into();
        } else {
            let result = match wanted {
                Some(name) => self.open_scene(plugin, name),
                None => self.new_scene(),
            };
            self.report(result);
            self.scene_menu = false;
        }
        area
    }
}
