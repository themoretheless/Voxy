//! Single shared EngineRuntime used identically by Standalone Player, Editor, and Headless tests.

mod actions;
mod carry;
mod context;
mod decals;
mod hearing;
mod input;
mod pad;
pub mod prefab;
mod project;
mod rebind;
mod replay;
mod runtime;
mod save;
mod scene;
mod scenes;
mod skins;
mod slots;
mod standalone;
mod terrain;
mod ui;

pub use actions::{ActionState, Control, InputAction, check_actions};
pub use context::EngineContext;
pub use input::{InputKey, InputState, MouseBtn, map_keycode};
pub use pad::{MAX_PADS, PadControl, PadState};
pub use project::{ASSET_DIR, GameSource, PAK_FILE, SCENE_FILE, load_game};
pub use rebind::{CONTROLS_FILE, Overrides, controls_path};
pub use replay::{Observation, Recorder, Tape, TapeEvent};
pub use runtime::{EngineRuntime, FixedClock, GamePlugin, collider_mesh};
pub use save::{GameKey, LoadGame, SaveGame, SaveInfo, open_save, resume_game, save_game};
pub use scene::SceneDocument;
pub use scenes::{LoadScene, MAIN_SCENE, SCENE_DIR, SCENE_SUFFIX, load_scene, scene_key};
pub use slots::{MAX_SAVE, MAX_SLOTS, SlotStore, saves_path, slot_root};
pub use standalone::{
    HeadlessRun, PlayOptions, QuickSave, capture_frame, map_mouse_btn, run_headless, run_player,
    run_standalone, write_text,
};
pub use terrain::{MAX_FILL, Terrain, VoxelEdit};
pub use ui::action_scene;
pub use v2_assets::EmbeddedFiles;
pub use v2_render::{FrameStats, RenderOptions, encode_png_rgba};
