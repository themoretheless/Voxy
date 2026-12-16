//! OpenCLI `1.0.0-alpha.16` command manifest definition for the unified `voxy` CLI.

use serde_json::Map;
use std::collections::BTreeMap;
use voxy_mcp::{
    OpenCliArgument, OpenCliArity, OpenCliChoice, OpenCliCommand, OpenCliDocument, OpenCliOption,
    ToolDef, build_opencli_document,
};

#[must_use]
pub fn build_voxy_opencli_spec(tools: &[ToolDef]) -> OpenCliDocument {
    let global_options = vec![
        flag_opt("compact", "Emit single-line compact JSON output"),
        str_opt(
            "project",
            &["p"],
            "Optional path to project.voxy or project root directory",
            false,
        ),
        flag_opt("help", "Print CLI usage summary"),
    ];
    let exit_codes = BTreeMap::from([
        ("0".to_owned(), "Success".to_owned()),
        (
            "1".to_owned(),
            "Tool, validation, or runtime execution error".to_owned(),
        ),
        ("2".to_owned(), "Invalid CLI arguments".to_owned()),
    ]);
    let mut commands = top_level_commands();
    for cmd in &mut commands {
        cmd.exit_codes = Some(exit_codes.clone());
    }
    build_opencli_document(
        "voxy",
        "Voxy Agent-First Engine & Editor OpenCLI",
        env!("CARGO_PKG_VERSION"),
        "Deterministic JSON-first CLI, Code Mode runner (TypeScript/JS + Rush), live editor controller, and MCP server for Voxy.",
        global_options,
        commands,
        tools,
    )
}

fn top_level_commands() -> Vec<OpenCliCommand> {
    vec![
        spec_cmd(),
        tools_cmd(),
        call_cmd(),
        codemode_cmd(),
        check_cmd(),
        export_cmd(),
        play_cmd(),
        editor_cmd(),
        mcp_cmd(),
    ]
}

fn spec_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "spec".to_owned(),
        description: Some("Emit the OpenCLI 1.0.0-alpha.16 specification document".to_owned()),
        options: vec![
            str_opt(
                "output",
                &["o"],
                "Optional file path to write opencli.json",
                false,
            ),
            flag_opt("compact", "Emit compact single-line JSON"),
        ],
        examples: vec!["voxy spec -o integrations/opencli/opencli.json".to_owned()],
        ..OpenCliCommand::default()
    }
}

fn tools_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "tools".to_owned(),
        aliases: vec!["search".to_owned()],
        description: Some(
            "Progressive discovery over Voxy MCP tools, resources, TypeScript .d.ts SDK, and Rush guide"
                .to_owned(),
        ),
        arguments: vec![pos_arg("query", 0, false, "Optional keyword filter")],
        options: vec![
            str_opt("domain", &["d"], "Filter by domain (project, assets, scene, prefabs, play, ui, world, package, render)", false),
            flag_opt("dts", "Include compact TypeScript .d.ts SDK declarations"),
            flag_opt("rush", "Include embedded Rush host SDK reference"),
            flag_opt("schemas", "Include full JSON input/output schemas"),
            flag_opt("read-only", "Return only read-only tools"),
            int_opt("limit", "Maximum tools returned (1..=100)"),
        ],
        examples: vec![
            "voxy tools scene --dts".to_owned(),
            "voxy tools --domain ui --schemas".to_owned(),
        ],
        ..OpenCliCommand::default()
    }
}

fn call_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "call".to_owned(),
        description: Some("Invoke any Voxy Engine MCP tool in-process with JSON or --set arguments".to_owned()),
        arguments: vec![pos_arg("tool", 0, true, "Registered MCP tool name (e.g. scene_get, viewport_render_offscreen)")],
        options: vec![
            str_opt("project", &["p"], "Path to project.voxy or project root directory", false),
            str_opt("args", &["a"], "Inline JSON object of tool arguments", false),
            str_opt("args-file", &[], "Path to JSON file containing tool arguments", false),
            str_opt("set", &["s"], "Repeatable dot-path assignment key.sub=value (supports @file, @json:file, @base64:file)", false),
            str_opt("output", &["o"], "Save first returned image/binary attachment to disk", false),
        ],
        examples: vec![
            "voxy call project_validate --project examples_project".to_owned(),
            "voxy call scene_ui_inspect --project examples/reference-3d-action --set query.node_id=hud-advance-btn".to_owned(),
        ],
        ..OpenCliCommand::default()
    }
}

fn codemode_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "codemode".to_owned(),
        aliases: vec!["exec".to_owned()],
        description: Some("Run a sandboxed Code Mode script (async TypeScript/JS or Rush) chaining multiple Voxy tools".to_owned()),
        options: vec![
            str_opt("eval", &["e"], "Inline TypeScript/JS or Rush script body", false),
            str_opt("file", &["f"], "Path to .ts, .js, or .r script file", false),
            choice_opt("lang", "Script language", &["auto", "typescript", "javascript", "rush"]),
            str_opt("project", &["p"], "Initial project.voxy or project root directory", false),
            str_opt("input", &["i"], "JSON object exposed as `input` inside the sandbox", false),
            flag_opt("read-only", "Block all mutating tools and stash writes"),
            int_opt("timeout-ms", "Execution wall-clock timeout in milliseconds"),
            int_opt("max-calls", "Maximum backend tool calls allowed"),
            str_opt("output", &["o"], "Write first forwarded image attachment to disk", false),
        ],
        examples: vec![
            "voxy codemode --project examples/reference-3d-action --read-only -e 'const ui = await tools.scene_ui_inspect(); return ui.nodes.map(node => node.id);'".to_owned(),
            "voxy codemode --project p --lang rush -e 'let info = mcp_call(\"project_info\", \"{}\"); { ok: true, info }'".to_owned(),
        ],
        ..OpenCliCommand::default()
    }
}

fn check_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "check".to_owned(),
        description: Some("Auto-detect and validate a Voxy project, .scene.json, .voxypkg, 3D model, or .r Rush script".to_owned()),
        arguments: vec![pos_arg("target", 0, true, "Path to project directory, project.voxy, .scene.json, .voxypkg, .gltf/.glb/.obj, or .r")],
        examples: vec!["voxy check project.voxy".to_owned()],
        ..OpenCliCommand::default()
    }
}

fn export_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "export".to_owned(),
        description: Some("Export a validated .voxypkg game package or render an offscreen Metal PNG from a project".to_owned()),
        arguments: vec![pos_arg("project", 0, true, "Path to project.voxy or project root")],
        options: vec![
            str_opt("output", &["o"], "Output path ending in .voxypkg or .png", true),
            str_opt("scene", &[], "Optional project-relative scene path to open before PNG render", false),
            int_opt("width", "Viewport width for .png export (64..=2048)"),
            int_opt("height", "Viewport height for .png export (64..=2048)"),
        ],
        examples: vec![
            "voxy export my_game -o dist/my_game.voxypkg".to_owned(),
            "voxy export my_game -o dist/shot.png --width 1280 --height 720".to_owned(),
        ],
        ..OpenCliCommand::default()
    }
}

fn play_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "play".to_owned(),
        description: Some(
            "Run deterministic HeadlessGame simulation ticks and inspect state + frame attribution"
                .to_owned(),
        ),
        arguments: vec![pos_arg(
            "project",
            0,
            true,
            "Path to project.voxy or project root",
        )],
        options: vec![
            int_opt(
                "ticks",
                "Number of fixed 60 Hz simulation ticks to step (default: 60)",
            ),
            str_opt("scene", &[], "Optional project-relative scene path", false),
            str_opt(
                "key",
                &[],
                "Optional keyboard KeyCode to hold during stepping (e.g. KeyW)",
                false,
            ),
        ],
        examples: vec!["voxy play my_game --ticks 120 --key KeyD".to_owned()],
        ..OpenCliCommand::default()
    }
}

fn editor_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "editor".to_owned(),
        description: Some(
            "Inspect, command, and capture a running live voxy_editor window".to_owned(),
        ),
        arguments: vec![
            pos_arg(
                "subcommand",
                0,
                true,
                "Action: status | navigation | capture | select | focus | reload | save | apply-prefab | profiler | undo | redo | play | command",
            ),
            pos_arg(
                "rest",
                1,
                false,
                "Optional object IDs or play state (on|off)",
            ),
        ],
        options: vec![
            str_opt(
                "project",
                &["p"],
                "Project directory or project.voxy",
                false,
            ),
            str_opt("live-dir", &[], "Explicit live bridge directory", false),
            str_opt(
                "output",
                &["o"],
                "PNG file path for `editor capture`",
                false,
            ),
            int_opt("width", "Capture width override"),
            int_opt("height", "Capture height override"),
            str_opt(
                "json",
                &[],
                "Raw LiveCommandPayload JSON for `editor command`",
                false,
            ),
        ],
        examples: vec![
            "voxy editor status --project my_game".to_owned(),
            "voxy editor navigation --project my_game".to_owned(),
            "voxy editor capture --project my_game -o live.png".to_owned(),
            "voxy editor select hero_1 --project my_game".to_owned(),
        ],
        ..OpenCliCommand::default()
    }
}

fn mcp_cmd() -> OpenCliCommand {
    OpenCliCommand {
        name: "mcp".to_owned(),
        description: Some("Start the Voxy Engine MCP server (stdio or loopback Streamable HTTP, full or --codemode)".to_owned()),
        interactive: true,
        arguments: vec![pos_arg("project", 0, false, "Optional initial project.voxy")],
        options: vec![
            flag_opt("codemode", "Expose compact 2-tool Code Mode surface (voxy_code_search + voxy_code_execute)"),
            str_opt("http", &[], "Bind loopback Streamable HTTP address (127.0.0.1:port)", false),
            int_opt("http-port", "Bind loopback Streamable HTTP on 127.0.0.1:<port>"),
            int_opt("page-size", "Pagination page size"),
        ],
        examples: vec![
            "voxy mcp --codemode".to_owned(),
            "voxy mcp my_game/project.voxy --codemode --http-port 8787".to_owned(),
        ],
        ..OpenCliCommand::default()
    }
}

fn pos_arg(name: &str, ordinal: usize, required: bool, desc: &str) -> OpenCliArgument {
    OpenCliArgument {
        name: name.to_owned(),
        description: Some(desc.to_owned()),
        required,
        ordinal,
        arity: Some(OpenCliArity {
            min: usize::from(required),
            max: 1,
        }),
        accepted_types: vec!["string".to_owned()],
        choices: Vec::new(),
    }
}

fn flag_opt(name: &str, desc: &str) -> OpenCliOption {
    OpenCliOption {
        name: name.to_owned(),
        aliases: vec![format!("no-{name}")],
        description: Some(desc.to_owned()),
        required: false,
        persistent: false,
        group: None,
        arity: Some(OpenCliArity { min: 0, max: 1 }),
        accepted_types: vec!["boolean".to_owned()],
        choices: Vec::new(),
        metadata: Map::new(),
    }
}

fn str_opt(name: &str, aliases: &[&str], desc: &str, required: bool) -> OpenCliOption {
    OpenCliOption {
        name: name.to_owned(),
        aliases: aliases.iter().map(|s| (*s).to_owned()).collect(),
        description: Some(desc.to_owned()),
        required,
        persistent: false,
        group: None,
        arity: Some(OpenCliArity { min: 1, max: 1 }),
        accepted_types: vec!["string".to_owned()],
        choices: Vec::new(),
        metadata: Map::new(),
    }
}

fn int_opt(name: &str, desc: &str) -> OpenCliOption {
    OpenCliOption {
        name: name.to_owned(),
        aliases: Vec::new(),
        description: Some(desc.to_owned()),
        required: false,
        persistent: false,
        group: None,
        arity: Some(OpenCliArity { min: 1, max: 1 }),
        accepted_types: vec!["integer".to_owned()],
        choices: Vec::new(),
        metadata: Map::new(),
    }
}

fn choice_opt(name: &str, desc: &str, choices: &[&str]) -> OpenCliOption {
    OpenCliOption {
        name: name.to_owned(),
        aliases: Vec::new(),
        description: Some(desc.to_owned()),
        required: false,
        persistent: false,
        group: None,
        arity: Some(OpenCliArity { min: 1, max: 1 }),
        accepted_types: vec!["string".to_owned()],
        choices: choices
            .iter()
            .map(|c| OpenCliChoice {
                value: (*c).to_owned(),
                description: None,
            })
            .collect(),
        metadata: Map::new(),
    }
}
