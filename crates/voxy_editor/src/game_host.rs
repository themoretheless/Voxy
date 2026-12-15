//! Executable game setup belongs to the host, separate from serialized resources.
//! Re-exports the platform-independent `GameHost` and `BehaviorSetup` contracts from `voxy_player`.
use std::path::Path;
pub use voxy_player::{BehaviorSetup, GameHost};

/// Run a project with application-owned codecs, behaviors and UI callbacks.
/// # Errors
/// Reports unsupported modes, invalid project data, setup and runtime failures.
pub fn run_project_with_host(
    path: &Path,
    mode: crate::ViewportMode,
    host: GameHost,
) -> Result<(), Box<dyn std::error::Error>> {
    crate::project_runtime::run_project_host(path, mode, host)
}

/// Builds independent registries, UI handlers and behavior instances for editor
/// Play and for the export worker. Implementations must be safe to call from
/// the export thread and must register the same schemas each time.
pub type GameHostFactory = fn() -> Result<GameHost, Box<dyn std::error::Error>>;

/// Opt the running Rust application into Build and Run in the editor. The
/// application must handle no arguments (embedded package) and
/// `--package FILE --game`. The project cannot select the executable.
/// # Errors
/// Reports factory, host executable, project, editor and shutdown failures.
pub fn run_editor_with_host_factory(
    path: &Path,
    factory: GameHostFactory,
) -> Result<(), Box<dyn std::error::Error>> {
    crate::project_runtime::run_compiled_editor(path, factory)
}
