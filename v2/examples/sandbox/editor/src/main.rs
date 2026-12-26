//! Development editor binary wrapping `SandboxGame` inside `v2_editor`.

use v2_sandbox_game::SandboxGame;

fn main() -> Result<(), String> {
    v2_editor::run_editor(SandboxGame)
}
