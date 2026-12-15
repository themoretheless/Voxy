//! Native game loading, simulation and presentation shared by desktop and mobile.
//! Platform entry points own the window, event loop, device and slot policy.

pub mod loader;
pub mod mobile;
pub mod render;
mod replay;
pub mod runtime;
