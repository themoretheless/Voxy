//! Single shared EngineRuntime used identically by Standalone Player, Editor, and Headless tests.

mod context;
mod input;
mod project;
mod runtime;
mod scene;
mod standalone;

pub use context::EngineContext;
pub use input::{InputKey, InputState, MouseBtn};
pub use project::{ASSET_DIR, GameSource, PAK_FILE, SCENE_FILE, load_game};
pub use runtime::{EngineRuntime, FixedClock, GamePlugin, collider_mesh};
pub use scene::SceneDocument;
pub use standalone::{
    capture_frame, map_keycode, map_mouse_btn, run_headless_screenshot, run_player, run_standalone,
};
pub use v2_render::FrameStats;
