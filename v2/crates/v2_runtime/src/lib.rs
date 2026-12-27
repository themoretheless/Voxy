//! Single shared EngineRuntime used identically by Standalone Player, Editor, and Headless tests.

mod actions;
mod carry;
mod context;
mod hearing;
mod input;
mod pad;
pub mod prefab;
mod project;
mod rebind;
mod runtime;
mod scene;
mod scenes;
mod standalone;

pub use actions::{ActionState, Control, InputAction, check_actions};
pub use context::EngineContext;
pub use input::{InputKey, InputState, MouseBtn, map_keycode};
pub use pad::{MAX_PADS, PadControl, PadState};
pub use project::{ASSET_DIR, GameSource, PAK_FILE, SCENE_FILE, load_game};
pub use rebind::{CONTROLS_FILE, Overrides, controls_path};
pub use runtime::{EngineRuntime, FixedClock, GamePlugin, collider_mesh};
pub use scene::SceneDocument;
pub use scenes::{LoadScene, MAIN_SCENE, SCENE_DIR, SCENE_SUFFIX, load_scene, scene_key};
pub use standalone::{
    capture_frame, map_mouse_btn, run_headless_screenshot, run_player, run_standalone,
};
pub use v2_assets::EmbeddedFiles;
pub use v2_render::FrameStats;
