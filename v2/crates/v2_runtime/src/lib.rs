//! Single shared EngineRuntime used identically by Standalone Player, Editor, and Headless tests.

mod context;
mod input;
mod runtime;
mod standalone;

pub use context::EngineContext;
pub use input::{InputKey, InputState, MouseBtn};
pub use runtime::{EngineRuntime, FixedClock, GamePlugin};
pub use standalone::{map_keycode, map_mouse_btn, run_headless_screenshot, run_standalone};
pub use v2_render::FrameStats;
