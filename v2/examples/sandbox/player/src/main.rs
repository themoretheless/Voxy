//! Standalone shipped player binary — ZERO dependency on `v2_editor`.

use v2_sandbox_game::SandboxGame;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--screenshot") {
        let out = args.get(1).map(String::as_str).unwrap_or("sandbox.png");
        let steps: u32 = args
            .iter()
            .position(|a| a == "--steps")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(20);
        let mut game = SandboxGame;
        let stats = v2_runtime::run_headless_screenshot(&mut game, 1280, 720, steps, out)?;
        println!(
            "SCREENSHOT OK {out} ({:.2} ms, chunks={}, quads={}, draws={})",
            stats.cpu_render_ms, stats.voxel_chunks, stats.voxel_quads, stats.mesh_draws
        );
        return Ok(());
    }
    v2_runtime::run_standalone(SandboxGame)
}
