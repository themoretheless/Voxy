//! Scene design MCP server (stdio). Usage: scene_design_mcp <path/to/scene.json>
#[path = "../../../tools/mcp_stdio.rs"]
mod mcp_stdio;
#[path = "scene_design_mcp/render.rs"]
mod render;
#[path = "scene_design_mcp/server.rs"]
mod server;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("usage: scene_design_mcp <path/to/scene.json>")?;
    let path = std::path::Path::new(&path);
    if !path.exists() {
        // Start a fresh scene with one root so a new design can begin immediately.
        std::fs::write(
            path,
            r#"{"version":1,"objects":[{"id":"root","parent":null,"name":"root","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{}}]}"#,
        )?;
    }
    let mut server = server::Server::open(path)?;
    mcp_stdio::serve(|request| server.dispatch(request))?;
    Ok(())
}
