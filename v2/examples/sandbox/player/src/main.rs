//! Standalone shipped player binary — ZERO dependency on `v2_editor`.

fn main() -> Result<(), String> {
    v2_runtime::run_player(v2_sandbox_game::SandboxGame)
}
