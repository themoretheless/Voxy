//! Project-scene MCP server supporting local stdio and loopback Streamable HTTP.
#[path = "procedural_preview/render.rs"]
mod render;
#[path = "scene_mcp/server.rs"]
mod server;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    voxy_editor::mcp::set_stdio_quiet(true);
    let (mode, rest) = voxy_mcp::parse_transport_args(std::env::args().skip(1))?;
    let (codemode, rest) = voxy_mcp::extract_codemode_flag(rest);
    let path = rest
        .into_iter()
        .next()
        .ok_or("usage: scene_mcp <path/to/project.voxy> [--codemode] [--http 127.0.0.1:port]")?;
    let raw_path = std::path::PathBuf::from(&path);
    let abs_path = if raw_path.is_absolute() {
        raw_path
    } else {
        std::env::current_dir()?.join(raw_path)
    };
    let desc_path = if abs_path.is_dir() && abs_path.join("project.voxy").is_file() {
        abs_path.join("project.voxy")
    } else {
        abs_path
    };
    let server = server::Server::open(&desc_path)?;
    let handler = std::sync::Arc::new(voxy_mcp::MutexMcpHandler::new(server));
    voxy_mcp::serve_maybe_codemode(handler, mode, codemode)?;
    Ok(())
}
