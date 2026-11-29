//! Unified Voxy Agent-First OpenCLI (`voxy`): deterministic JSON output, OpenCLI `1.0.0-alpha.16`
//! spec generation, Code Mode script execution, live editor bridge control, and MCP server launcher.

pub mod args;
pub mod spec;
pub mod workflows;

use args::{ParsedFlags, tokenize_flags};
use serde_json::{Value, json};
use std::path::Path;

const GLOBAL_BOOL_FLAGS: &[&str] = &[
    "compact",
    "help",
    "h",
    "dts",
    "rush",
    "schemas",
    "read-only",
    "codemode",
    "code-mode",
];

pub fn run_opencli_process<I, S>(raw_args: I) -> i32
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let collected: Vec<String> = raw_args.into_iter().map(Into::into).collect();
    if collected.first().is_some_and(|s| s == "mcp") {
        if let Err(err) = crate::mcp::run_cli(collected.into_iter().skip(1)) {
            let payload = json!({
                "ok": false,
                "error": { "code": "MCP_SERVER_ERROR", "message": err.to_string() }
            });
            println!("{payload}");
            return 1;
        }
        return 0;
    }

    let compact_hint = collected.iter().any(|a| a == "--compact");
    match execute_cli_vec(&collected) {
        Ok(payload) => {
            emit_json(&payload, compact_hint);
            0
        }
        Err((code, err_code, message)) => {
            let payload = json!({
                "ok": false,
                "error": {
                    "code": err_code,
                    "message": message,
                }
            });
            emit_json(&payload, compact_hint);
            code
        }
    }
}

pub fn execute_cli_vec(raw_args: &[String]) -> Result<Value, (i32, &'static str, String)> {
    if raw_args.is_empty() || raw_args.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(help_json());
    }
    let sub = raw_args[0].as_str();
    let tail = &raw_args[1..];
    match sub {
        "spec" => {
            let flags = parse_or_usage(tail)?;
            run_spec_command(&flags).map_err(exec_err)
        }
        "tools" | "search" => {
            let flags = parse_or_usage(tail)?;
            workflows::run_tools_discovery(&flags).map_err(exec_err)
        }
        "call" => {
            let flags = parse_or_usage(tail)?;
            workflows::run_direct_call(&flags).map_err(exec_err)
        }
        "rpc" => run_rpc_subcommand(tail),
        "codemode" | "exec" => {
            let flags = parse_or_usage(tail)?;
            workflows::run_codemode_cli(&flags).map_err(exec_err)
        }
        "check" => {
            let flags = parse_or_usage(tail)?;
            workflows::run_check_cli(&flags).map_err(exec_err)
        }
        "export" => {
            let flags = parse_or_usage(tail)?;
            workflows::run_export_cli(&flags).map_err(exec_err)
        }
        "play" => {
            let flags = parse_or_usage(tail)?;
            workflows::run_play_cli(&flags).map_err(exec_err)
        }
        "editor" => {
            let flags = parse_or_usage(tail)?;
            workflows::run_editor_cli(&flags).map_err(exec_err)
        }
        other => Err((
            2,
            "UNKNOWN_COMMAND",
            format!(
                "unknown subcommand `{other}`; expected spec|tools|call|rpc|codemode|check|export|play|editor|mcp"
            ),
        )),
    }
}

fn run_spec_command(flags: &ParsedFlags) -> Result<Value, String> {
    crate::mcp::set_stdio_quiet(true);
    let server = crate::mcp::EngineMcpServer::new(None, None)?;
    let doc = spec::build_voxy_opencli_spec(&voxy_mcp::McpHandler::list_tools(&server));
    let val = serde_json::to_value(&doc).map_err(|e| e.to_string())?;
    if let Some(out) = flags.first_opt(&["output", "o"]) {
        let path = Path::new(out);
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create dir `{}`: {e}", parent.display()))?;
        }
        let pretty = serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?;
        voxy_assets::save_atomic_file(path, &pretty, 8 * 1024 * 1024)
            .map_err(|e| format!("write `{}`: {e}", path.display()))?;
        return Ok(json!({
            "ok": true,
            "opencli": doc.opencli_version,
            "written": path.display().to_string(),
            "commands": doc.commands.len(),
            "totalMcpTools": doc.metadata.get("totalMcpTools"),
        }));
    }
    Ok(val)
}

fn run_rpc_subcommand(tail: &[String]) -> Result<Value, (i32, &'static str, String)> {
    if tail.len() < 2 {
        return Err((
            2,
            "USAGE_ERROR",
            "`voxy rpc` requires `<DOMAIN> <TOOL> [--flag value ...]`".to_owned(),
        ));
    }
    let domain = &tail[0];
    let short_or_full = &tail[1];
    let flags = tokenize_flags(&tail[2..], GLOBAL_BOOL_FLAGS).map_err(|m| (2, "USAGE_ERROR", m))?;
    workflows::run_rpc_domain_call(domain, short_or_full, &flags).map_err(exec_err)
}

fn parse_or_usage(tail: &[String]) -> Result<ParsedFlags, (i32, &'static str, String)> {
    tokenize_flags(tail, GLOBAL_BOOL_FLAGS).map_err(|m| (2, "USAGE_ERROR", m))
}

fn exec_err(msg: String) -> (i32, &'static str, String) {
    (1, "EXECUTION_ERROR", msg)
}

fn emit_json(value: &Value, compact: bool) {
    let rendered = if compact {
        serde_json::to_string(value)
    } else {
        serde_json::to_string_pretty(value)
    };
    if let Ok(text) = rendered {
        println!("{text}");
    }
}

fn help_json() -> Value {
    json!({
        "ok": true,
        "binary": "voxy",
        "version": env!("CARGO_PKG_VERSION"),
        "opencli": voxy_mcp::OPENCLI_SPEC_VERSION,
        "commands": [
            { "name": "spec", "summary": "Emit OpenCLI 1.0.0-alpha.16 specification (voxy spec -o opencli.json)" },
            { "name": "tools", "summary": "Progressive discovery over MCP tools, .d.ts SDK, and Rush guide" },
            { "name": "call", "summary": "Call any Voxy MCP tool with JSON / --set / @file / -o attachment" },
            { "name": "rpc", "summary": "Schema-typed domain RPC wrapper (voxy rpc <domain> <tool> --flag val)" },
            { "name": "codemode", "summary": "Run async TypeScript/JS or Rush Code Mode script (-e / -f)" },
            { "name": "check", "summary": "Validate project.voxy, .scene.json, .voxypkg, .gltf/.glb/.obj, or .r" },
            { "name": "export", "summary": "Export .voxypkg package or offscreen Metal .png render" },
            { "name": "play", "summary": "Run deterministic HeadlessGame simulation ticks" },
            { "name": "editor", "summary": "Inspect, command, and capture a live voxy_editor window" },
            { "name": "mcp", "summary": "Start Voxy MCP server (stdio or --http, full or --codemode)" }
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Value {
        let vec: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        execute_cli_vec(&vec).expect("opencli command should succeed")
    }

    #[test]
    fn opencli_spec_tools_call_rpc_codemode_and_check_work() {
        let spec_json = run(&["spec"]);
        assert_eq!(spec_json["opencli"], voxy_mcp::OPENCLI_SPEC_VERSION);
        assert!(spec_json["commands"].as_array().unwrap().len() >= 9);

        let tools_json = run(&["tools", "scene", "--dts", "--rush"]);
        assert_eq!(tools_json["ok"], true);
        assert!(
            tools_json["typescript"]
                .as_str()
                .unwrap()
                .contains("scene_get")
        );
        assert!(
            tools_json["rush_guide"]
                .as_str()
                .unwrap()
                .contains("scene_get")
        );

        let dir = std::env::temp_dir().join(format!(
            "voxy-opencli-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let proj_dir = dir.join("game");

        let created = run(&[
            "call",
            "project_create",
            "--set",
            &format!("directory={}", proj_dir.display()),
            "--set",
            "name=OpenCLI Test",
        ]);
        assert_eq!(created["ok"], true);

        let rpc_val = run(&[
            "rpc",
            "project",
            "validate",
            "--project",
            &proj_dir.display().to_string(),
        ]);
        assert_eq!(rpc_val["ok"], true);
        assert_eq!(rpc_val["data"]["valid"], true);

        let check_val = run(&["check", &proj_dir.display().to_string()]);
        assert_eq!(check_val["ok"], true);
        assert_eq!(check_val["data"]["valid"], true);

        let rush_cm = run(&[
            "codemode",
            "--project",
            &proj_dir.display().to_string(),
            "--lang",
            "rush",
            "-e",
            "let info = mcp_call(\"project_info\", \"{}\")\n{ ok: true, name: json_get(info, \"/name\") }",
        ]);
        assert_eq!(rush_cm["ok"], true);
        assert_eq!(rush_cm["result"]["name"], "OpenCLI Test");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
