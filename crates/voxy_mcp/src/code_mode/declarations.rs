//! Compact TypeScript `.d.ts` and Rush SDK signature synthesis from MCP `ToolDef` JSON Schemas.

use crate::types::ToolDef;
use serde_json::Value;

const MAX_DEPTH: usize = 6;

#[must_use]
pub fn infer_tool_domain(name: &str) -> &'static str {
    if ["scene_ui_", "play_ui_", "editor_ui_"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
    {
        "ui"
    } else if name.starts_with("world_") {
        "world"
    } else if name.starts_with("project_") {
        "project"
    } else if name.starts_with("asset_") {
        "assets"
    } else if name.starts_with("scene_") || name == "component_schemas" {
        "scene"
    } else if name.starts_with("prefab_") {
        "prefabs"
    } else if name.starts_with("play_") {
        "play"
    } else if name.starts_with("package_") {
        "package"
    } else if name.starts_with("viewport_") || name.starts_with("editor_window_") {
        "render"
    } else if name.starts_with("model_")
        || name.starts_with("film_")
        || name.starts_with("view_")
        || name.starts_with("viewer_")
    {
        "model"
    } else if name.starts_with("street_") {
        "street"
    } else if name.starts_with("voxy_code_") {
        "codemode"
    } else {
        "client"
    }
}

#[must_use]
pub fn json_schema_to_ts(schema: Option<&Value>, depth: usize) -> String {
    let Some(schema) = schema else {
        return "unknown".to_owned();
    };
    if depth > MAX_DEPTH {
        return "unknown".to_owned();
    }
    if let Some(c) = schema.get("const") {
        return c.to_string();
    }
    if let Some(arr) = schema.get("enum").and_then(Value::as_array)
        && !arr.is_empty()
    {
        return arr
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join(" | ");
    }
    for union_key in ["anyOf", "oneOf"] {
        if let Some(arr) = schema.get(union_key).and_then(Value::as_array)
            && !arr.is_empty()
        {
            let mut branches = Vec::new();
            for item in arr {
                let rendered = json_schema_to_ts(Some(item), depth + 1);
                if !branches.contains(&rendered) {
                    branches.push(rendered);
                }
            }
            return branches.join(" | ");
        }
    }
    if let Some(types) = schema.get("type").and_then(Value::as_array) {
        let mut parts = Vec::new();
        for t in types {
            if let Some(s) = t.as_str() {
                parts.push(scalar_type_to_ts(s));
            }
        }
        if !parts.is_empty() {
            return parts.join(" | ");
        }
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("string") => "string".to_owned(),
        Some("number" | "integer") => "number".to_owned(),
        Some("boolean") => "boolean".to_owned(),
        Some("null") => "null".to_owned(),
        Some("array") => {
            if let Some(min) = schema.get("minItems").and_then(Value::as_u64)
                && let Some(max) = schema.get("maxItems").and_then(Value::as_u64)
                && min == max
                && (1..=4).contains(&min)
            {
                let elem = json_schema_to_ts(schema.get("items"), depth + 1);
                return format!("[{}]", vec![elem; min as usize].join(", "));
            }
            let inner = json_schema_to_ts(schema.get("items"), depth + 1);
            if inner.contains(" | ") {
                format!("Array<{inner}>")
            } else {
                format!("{inner}[]")
            }
        }
        Some("object") | None if schema.get("properties").is_some() => {
            let Some(props) = schema.get("properties").and_then(Value::as_object) else {
                return "Record<string, unknown>".to_owned();
            };
            if props.is_empty() {
                return "Record<string, never>".to_owned();
            }
            let required: Vec<&str> = schema
                .get("required")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let fields: Vec<String> = props
                .iter()
                .map(|(k, v)| {
                    let opt = if required.contains(&k.as_str()) {
                        ""
                    } else {
                        "?"
                    };
                    format!(
                        "{}{opt}: {}",
                        format_ts_ident(k),
                        json_schema_to_ts(Some(v), depth + 1)
                    )
                })
                .collect();
            format!("{{ {} }}", fields.join("; "))
        }
        Some("object") => "Record<string, unknown>".to_owned(),
        _ => "unknown".to_owned(),
    }
}

fn scalar_type_to_ts(raw: &str) -> &'static str {
    match raw {
        "string" => "string",
        "number" | "integer" => "number",
        "boolean" => "boolean",
        "null" => "null",
        "array" => "unknown[]",
        "object" => "Record<string, unknown>",
        _ => "unknown",
    }
}

fn format_ts_ident(key: &str) -> String {
    let valid = !key.is_empty()
        && key
            .bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_alphabetic() || b == b'_' || (i > 0 && b.is_ascii_digit()));
    if valid {
        key.to_owned()
    } else {
        serde_json::to_string(key).unwrap_or_else(|_| format!("\"{key}\""))
    }
}

fn sanitize_comment(text: &str) -> String {
    text.replace("*/", "* /")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[must_use]
pub fn render_typescript_declarations(tools: &[ToolDef], include_header: bool) -> String {
    let mut lines = Vec::new();
    if include_header {
        lines.push("// Auto-generated Voxy Code Mode TypeScript SDK declarations".to_owned());
        lines.push("interface VoxySandboxAttachment {".to_owned());
        lines.push(
            "  readonly kind: \"image\" | \"audio\" | \"resource\" | \"resource_link\";".to_owned(),
        );
        lines.push("  readonly tool: string;".to_owned());
        lines.push("  readonly mime_type?: string;".to_owned());
        lines.push("  readonly uri?: string;".to_owned());
        lines.push("  readonly byte_length: number;".to_owned());
        lines.push("  readonly text?: string;".to_owned());
        lines.push("  readonly data_base64?: string;".to_owned());
        lines.push("}".to_owned());
        lines.push("interface VoxyStashEntry { key: string; blake3: string; byte_length: number; updated_at_unix_ms: number; }".to_owned());
        lines.push("declare const input: Readonly<Record<string, unknown>>;".to_owned());
        lines.push("declare const voxy: {".to_owned());
        lines.push("  call<T = Record<string, unknown>>(toolName: string, args?: Record<string, unknown>): Promise<T>;".to_owned());
        lines.push("  callWithAttachments<T = Record<string, unknown>>(toolName: string, args?: Record<string, unknown>): Promise<{ data: T; attachments: VoxySandboxAttachment[] }>;".to_owned());
        lines.push("  readResource<T = unknown>(uri: string): Promise<T>;".to_owned());
        lines.push("  search(options?: { query?: string; domain?: string; read_only_only?: boolean; include_schemas?: boolean; include_typescript?: boolean; limit?: number }): Promise<unknown>;".to_owned());
        lines.push("  stash: {".to_owned());
        lines.push("    put(key: string, value: unknown): Promise<VoxyStashEntry>;".to_owned());
        lines.push("    get<T = unknown>(key: string): Promise<T | null>;".to_owned());
        lines.push("    list(): Promise<VoxyStashEntry[]>;".to_owned());
        lines.push("    delete(key: string): Promise<boolean>;".to_owned());
        lines.push("    clear(): Promise<{ cleared: number }>;".to_owned());
        lines.push("  };".to_owned());
        lines.push("};".to_owned());
    }
    lines.push("declare namespace tools {".to_owned());
    for tool in tools {
        let domain = infer_tool_domain(&tool.name);
        let ro = if tool
            .annotations
            .as_ref()
            .and_then(|a| a.read_only_hint)
            .unwrap_or(false)
        {
            "readOnly"
        } else {
            "mutating"
        };
        let summary = sanitize_comment(&tool.description);
        lines.push(format!("  /** [{domain}, {ro}] {summary} */"));
        let input_ts = json_schema_to_ts(Some(&tool.input_schema), 0);
        let output_ts = tool.output_schema.as_ref().map_or_else(
            || "Record<string, unknown>".to_owned(),
            |s| json_schema_to_ts(Some(s), 0),
        );
        let has_required = tool
            .input_schema
            .get("required")
            .and_then(Value::as_array)
            .is_some_and(|r| !r.is_empty());
        let opt = if has_required { "" } else { "?" };
        lines.push(format!(
            "  function {}(args{opt}: {input_ts}): Promise<{output_ts}>;",
            format_ts_ident(&tool.name)
        ));
    }
    lines.push("}".to_owned());
    lines.join("\n")
}

#[must_use]
pub fn render_rush_guide(tools: &[ToolDef]) -> String {
    let mut lines = vec![
        "// Voxy Code Mode — Embedded Rush (`language: \"rush\"`) Quick Reference".to_owned(),
        "// Globals & host functions:".to_owned(),
        "//   input                                (bound Rush record/value from `input` argument)".to_owned(),
        "//   input_json() -> str                  (JSON string of `input` argument)".to_owned(),
        "//   mcp_call(tool: str, args_json: str) -> str          (invoke backend tool, returns structured JSON string)".to_owned(),
        "//   mcp_call_full(tool: str, args_json: str) -> str     (returns `{ data, attachments }` JSON string)".to_owned(),
        "//   mcp_resource(uri: str) -> str        (read MCP resource URI as JSON/text string)".to_owned(),
        "//   mcp_search(query: str) -> str        (search tool/resource catalog as JSON string)".to_owned(),
        "//   json_get(json_str: str, ptr: str) -> str   (extract string or sub-JSON at pointer `/a/0/b`)".to_owned(),
        "//   json_num(json_str: str, ptr: str) -> number".to_owned(),
        "//   json_bool(json_str: str, ptr: str) -> bool".to_owned(),
        "//   json_len(json_str: str, ptr: str) -> number".to_owned(),
        "//   stash_put(key: str, json_str: str) -> str".to_owned(),
        "//   stash_get(key: str) -> str           (\"null\" when absent)".to_owned(),
        "//   stash_list() -> str".to_owned(),
        "//   stash_delete(key: str) -> bool".to_owned(),
        "//   stash_clear() -> number".to_owned(),
        "//   log_msg(message: str) -> null        (append to execution logs[])".to_owned(),
        "// Registered backend tools:".to_owned(),
    ];
    for tool in tools {
        let req: Vec<&str> = tool
            .input_schema
            .get("required")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        lines.push(format!(
            "//   - {} (required: [{}])",
            tool.name,
            req.join(", ")
        ));
    }
    lines.join("\n")
}
