//! Voxy MCP Code Mode: progressive 2-meta-tool discovery (`voxy_code_search` + `voxy_code_execute`),
//! `.d.ts` and Rush SDK synthesis, bounded LRU session scratchpad (`SessionStash`), and dual
//! sandboxed execution (async TypeScript/JavaScript via `node:vm` + in-process Rush).

pub mod declarations;
mod js_exec;
mod rush_exec;
pub mod stash;
mod tracker;
pub mod types;

pub use declarations::{
    infer_tool_domain, json_schema_to_ts, render_rush_guide, render_typescript_declarations,
};
pub use rush_exec::check_rush_syntax;
pub use stash::{SessionStash, StashEntrySummary};
pub use types::{
    AttachmentSummary, CODE_MODE_DEFAULT_TIMEOUT_MS, CODE_MODE_DEFAULT_TOOL_CALLS,
    CODE_MODE_MAX_CODE_CHARS, CODE_MODE_MAX_QUERY_CHARS, CODE_MODE_MAX_TIMEOUT_MS,
    CODE_MODE_MAX_TOOL_CALLS, CodeLanguage, ExecuteOptions, ExecuteReport, ResolvedLanguage,
    SearchOptions, ToolCallTrace,
};

use crate::context::RequestContext;
use crate::router::{McpHandler, RpcError};
use crate::types::{
    CallToolResult, CompleteParams, CompletionValues, ContentBlock, GetPromptResult,
    PromptArgument, PromptDef, PromptMessage, ResourceContents, ResourceDef, ResourceTemplateDef,
    ServerConfig, ToolAnnotations, ToolDef,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

pub const CODEMODE_GUIDE_URI: &str = "codemode://guide";
pub const CODEMODE_TYPES_URI: &str = "codemode://types.d.ts";
pub const CODEMODE_RUSH_URI: &str = "codemode://rush-sdk.r";
pub const CODEMODE_PROMPT_NAME: &str = "codemode_workflow";

pub struct CodeModeHandler<H> {
    inner: Arc<H>,
    stash: Arc<SessionStash>,
    meta_tools: Vec<ToolDef>,
}

impl<H: fmt::Debug> fmt::Debug for CodeModeHandler<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodeModeHandler")
            .field("inner", &self.inner)
            .field("stash", &self.stash)
            .finish_non_exhaustive()
    }
}

impl<H: McpHandler + 'static> CodeModeHandler<H> {
    #[must_use]
    pub fn new(inner: Arc<H>) -> Self {
        let backend_tools = inner.list_tools();
        let meta_tools = build_codemode_tools(&backend_tools);
        Self {
            inner,
            stash: Arc::new(SessionStash::default()),
            meta_tools,
        }
    }

    #[must_use]
    pub fn inner(&self) -> &Arc<H> {
        &self.inner
    }

    #[must_use]
    pub fn stash(&self) -> &Arc<SessionStash> {
        &self.stash
    }

    pub fn search(&self, opts: &SearchOptions) -> Result<Value, String> {
        search_catalog(self.inner.as_ref(), opts)
    }

    pub fn execute(
        &self,
        ctx: &RequestContext,
        opts: &ExecuteOptions,
    ) -> Result<ExecuteReport, String> {
        let session_stash = ctx.session_stash(&self.stash);
        execute_code(self.inner.clone(), session_stash, ctx, opts)
    }
}

impl<H: McpHandler + 'static> McpHandler for CodeModeHandler<H> {
    fn config(&self) -> ServerConfig {
        let mut cfg = self.inner.config();
        cfg.name = format!("{}-codemode", cfg.name);
        let base_inst = cfg.instructions.take().unwrap_or_default();
        cfg.instructions = Some(format!(
            "Code Mode active: discover backend capabilities with `voxy_code_search` (or read `{CODEMODE_GUIDE_URI}` / `{CODEMODE_TYPES_URI}`) and chain multi-step workflows in a single turn with `voxy_code_execute` (async TypeScript/JavaScript via `tools.<name>(args)` / `voxy.*`, or embedded Rush via `language: \"rush\"`). {base_inst}"
        ));
        cfg
    }

    fn list_tools(&self) -> Vec<ToolDef> {
        self.meta_tools.clone()
    }

    fn call_tool(
        &self,
        ctx: &RequestContext,
        name: &str,
        arguments: Value,
    ) -> Result<CallToolResult, String> {
        match name {
            "voxy_code_search" => {
                let opts = parse_search_tool_args(&arguments)?;
                let payload = self.search(&opts)?;
                Ok(CallToolResult::structured(payload))
            }
            "voxy_code_execute" => {
                let opts = parse_execute_tool_args(&arguments)?;
                let forward = opts.forward_attachments;
                let report = self.execute(ctx, &opts)?;
                let wire = report.to_wire_json();
                let mut res = CallToolResult::structured(wire);
                if forward && !report.raw_attachments.is_empty() {
                    res.content.extend(report.raw_attachments);
                }
                Ok(res)
            }
            other => Err(format!(
                "unknown Code Mode tool `{other}`; use `voxy_code_search` and `voxy_code_execute`"
            )),
        }
    }

    fn list_resources(&self) -> Vec<ResourceDef> {
        let mut out = vec![
            ResourceDef {
                uri: CODEMODE_GUIDE_URI.to_owned(),
                name: "codemode_guide".to_owned(),
                title: Some("Voxy Code Mode Guide".to_owned()),
                description: Some(
                    "Progressive discovery + TypeScript and Rush sandbox execution manual"
                        .to_owned(),
                ),
                mime_type: Some("text/markdown".to_owned()),
                size: None,
            },
            ResourceDef {
                uri: CODEMODE_TYPES_URI.to_owned(),
                name: "codemode_types".to_owned(),
                title: Some("Voxy Code Mode TypeScript SDK (.d.ts)".to_owned()),
                description: Some(
                    "Auto-generated TypeScript ambient declarations for all backend MCP tools"
                        .to_owned(),
                ),
                mime_type: Some("application/typescript".to_owned()),
                size: None,
            },
            ResourceDef {
                uri: CODEMODE_RUSH_URI.to_owned(),
                name: "codemode_rush_sdk".to_owned(),
                title: Some("Voxy Code Mode Rush Reference".to_owned()),
                description: Some(
                    "Host function signatures for in-process Rush Code Mode scripts".to_owned(),
                ),
                mime_type: Some("text/plain".to_owned()),
                size: None,
            },
        ];
        out.extend(self.inner.list_resources());
        out
    }

    fn list_resource_templates(&self) -> Vec<ResourceTemplateDef> {
        self.inner.list_resource_templates()
    }

    fn read_resource(
        &self,
        ctx: &RequestContext,
        uri: &str,
    ) -> Result<Vec<ResourceContents>, RpcError> {
        if let Some((mime, text)) = render_builtin_resource_text(self.inner.as_ref(), uri) {
            return Ok(vec![ResourceContents {
                uri: uri.to_owned(),
                mime_type: Some(mime.to_owned()),
                text: Some(text),
                blob: None,
            }]);
        }
        self.inner.read_resource(ctx, uri)
    }

    fn list_prompts(&self) -> Vec<PromptDef> {
        let mut out = vec![PromptDef {
            name: CODEMODE_PROMPT_NAME.to_owned(),
            title: Some("Voxy Code Mode Workflow".to_owned()),
            description: Some(
                "Recommended search-then-execute workflow for Voxy Code Mode".to_owned(),
            ),
            arguments: vec![PromptArgument {
                name: "goal".to_owned(),
                description: Some("Scene, asset, render, or gameplay objective".to_owned()),
                required: false,
            }],
        }];
        out.extend(self.inner.list_prompts());
        out
    }

    fn get_prompt(
        &self,
        ctx: &RequestContext,
        name: &str,
        arguments: Value,
    ) -> Result<GetPromptResult, RpcError> {
        if name == CODEMODE_PROMPT_NAME {
            let goal = arguments.get("goal").and_then(Value::as_str).unwrap_or(
                "inspect scene state, edit it, and verify changes using structured tool results",
            );
            let text = format!(
                "Goal: {goal}\n\n1. Call `voxy_code_search` with focused keywords or domain filters (`include_typescript: true`) to load only the signatures you need.\n2. Call `voxy_code_execute` once with an async TypeScript script (or `language: \"rush\"` for zero-subprocess embedded Rush) chaining `await tools.<tool>(...)`, keeping heavy intermediates in `await voxy.stash.put(key, data)` and returning a concise summary."
            );
            return Ok(GetPromptResult {
                description: Some("Voxy Code Mode progressive workflow".to_owned()),
                messages: vec![PromptMessage {
                    role: "user".to_owned(),
                    content: ContentBlock::Text { text },
                }],
            });
        }
        self.inner.get_prompt(ctx, name, arguments)
    }

    fn complete(
        &self,
        ctx: &RequestContext,
        params: &CompleteParams,
    ) -> Result<CompletionValues, RpcError> {
        self.inner.complete(ctx, params)
    }
}

pub fn execute_code<H: McpHandler + 'static>(
    handler: Arc<H>,
    stash: Arc<SessionStash>,
    ctx: &RequestContext,
    opts: &ExecuteOptions,
) -> Result<ExecuteReport, String> {
    if opts.code.trim().is_empty() {
        return Err("`code` must be a non-empty script".to_owned());
    }
    if opts.code.len() > CODE_MODE_MAX_CODE_CHARS {
        return Err(format!(
            "`code` length ({} bytes) exceeds limit {CODE_MODE_MAX_CODE_CHARS}",
            opts.code.len()
        ));
    }
    match opts.language.resolve(&opts.code) {
        ResolvedLanguage::Rush => rush_exec::execute_rush_script(handler, stash, ctx, opts),
        ResolvedLanguage::JsTs => js_exec::execute_js_script(handler, stash, ctx, opts),
    }
}

pub fn search_catalog<H: McpHandler>(handler: &H, opts: &SearchOptions) -> Result<Value, String> {
    let query = opts.query.as_deref().unwrap_or("").trim();
    if query.len() > CODE_MODE_MAX_QUERY_CHARS {
        return Err(format!(
            "`query` length ({}) exceeds limit {CODE_MODE_MAX_QUERY_CHARS}",
            query.len()
        ));
    }
    let tokens: Vec<String> = query
        .to_ascii_lowercase()
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    let domain_filter = opts
        .domain
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let limit = if opts.limit == 0 {
        25
    } else {
        opts.limit.clamp(1, 100)
    };

    let all_tools = handler.list_tools();
    let mut domains = BTreeSet::new();
    let mut scored: Vec<(i32, ToolDef)> = Vec::new();
    for tool in &all_tools {
        let domain = infer_tool_domain(&tool.name);
        domains.insert(domain.to_owned());
        let is_ro = tool
            .annotations
            .as_ref()
            .and_then(|a| a.read_only_hint)
            .unwrap_or(false);
        if opts.read_only_only && !is_ro {
            continue;
        }
        if let Some(df) = &domain_filter
            && domain != df
        {
            continue;
        }
        let score = score_tool(tool, domain, &tokens);
        if tokens.is_empty() || score > 0 {
            scored.push((score, tool.clone()));
        }
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    let total_matches = scored.len();
    let selected: Vec<ToolDef> = scored.into_iter().take(limit).map(|(_, t)| t).collect();

    let matches_json: Vec<Value> = selected
        .iter()
        .map(|t| format_tool_match(t, opts.include_schemas))
        .collect();
    let resources: Vec<Value> = handler
        .list_resources()
        .into_iter()
        .take(32)
        .map(|r| json!({ "uri": r.uri, "name": r.name, "description": r.description, "mimeType": r.mime_type }))
        .collect();
    let templates: Vec<Value> = handler
        .list_resource_templates()
        .into_iter()
        .map(|t| json!({ "uriTemplate": t.uri_template, "name": t.name, "description": t.description }))
        .collect();

    Ok(json!({
        "total_tools": all_tools.len(),
        "total_matches": total_matches,
        "returned": matches_json.len(),
        "domains": domains,
        "tools": matches_json,
        "typescript": opts.include_typescript.then(|| render_typescript_declarations(&selected, true)),
        "rush_guide": opts.include_rush.then(|| render_rush_guide(&selected)),
        "resources": resources,
        "resource_templates": templates,
    }))
}

fn score_tool(tool: &ToolDef, domain: &str, tokens: &[String]) -> i32 {
    if tokens.is_empty() {
        return 1;
    }
    let name_lc = tool.name.to_ascii_lowercase();
    let desc_lc = tool.description.to_ascii_lowercase();
    let title_lc = tool.title.as_deref().unwrap_or("").to_ascii_lowercase();
    let mut total = 0i32;
    for tok in tokens {
        let mut hit = 0i32;
        if name_lc == *tok {
            hit += 20;
        } else if name_lc.starts_with(tok) {
            hit += 12;
        } else if name_lc.contains(tok) {
            hit += 8;
        }
        if domain == tok {
            hit += 6;
        }
        if title_lc.contains(tok) {
            hit += 4;
        }
        if desc_lc.contains(tok) {
            hit += 2;
        }
        if hit == 0 {
            return 0;
        }
        total += hit;
    }
    total
}

fn format_tool_match(tool: &ToolDef, include_schemas: bool) -> Value {
    let required: Vec<&str> = tool
        .input_schema
        .get("required")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let properties: Vec<&str> = tool
        .input_schema
        .get("properties")
        .and_then(Value::as_object)
        .map(|m| m.keys().map(String::as_str).collect())
        .unwrap_or_default();
    let read_only = tool
        .annotations
        .as_ref()
        .and_then(|a| a.read_only_hint)
        .unwrap_or(false);
    let mut obj = json!({
        "name": tool.name,
        "domain": infer_tool_domain(&tool.name),
        "title": tool.title,
        "description": tool.description,
        "read_only": read_only,
        "required_args": required,
        "arg_names": properties,
    });
    if include_schemas && let Some(map) = obj.as_object_mut() {
        map.insert("input_schema".to_owned(), tool.input_schema.clone());
        if let Some(out) = &tool.output_schema {
            map.insert("output_schema".to_owned(), out.clone());
        }
    }
    obj
}

pub(crate) fn read_codemode_resource<H: McpHandler>(handler: &H, uri: &str) -> Option<Value> {
    let (mime, text) = render_builtin_resource_text(handler, uri)?;
    Some(json!({
        "uri": uri,
        "mimeType": mime,
        "text": text,
    }))
}

fn render_builtin_resource_text<H: McpHandler>(
    handler: &H,
    uri: &str,
) -> Option<(&'static str, String)> {
    let tools = handler.list_tools();
    match uri {
        CODEMODE_GUIDE_URI => Some(("text/markdown", render_guide_markdown(&tools))),
        CODEMODE_TYPES_URI => Some((
            "application/typescript",
            render_typescript_declarations(&tools, true),
        )),
        CODEMODE_RUSH_URI => Some(("text/plain", render_rush_guide(&tools))),
        _ => None,
    }
}

fn render_guide_markdown(tools: &[ToolDef]) -> String {
    let mut domains = BTreeSet::new();
    for t in tools {
        domains.insert(infer_tool_domain(&t.name));
    }
    let dom_list = domains.into_iter().collect::<Vec<_>>().join(", ");
    let (search, context, ts, rush) = if tools.iter().any(|tool| tool.name == "scene_ui_inspect") {
        (
            r#"{ "domain": "ui", "include_typescript": true, "include_schemas": true }"#,
            "Open a project first. These read-only examples inspect the first page of the active scene.",
            r"const ui = await tools.scene_ui_inspect();
const buttons = ui.nodes.filter(node => node.acceptsPress).map(node => node.id);
return { revision: ui.revision, total: ui.total, buttons, nextOffset: ui.nextOffset };",
            r#"let ui = mcp_call("scene_ui_inspect", "{}")
{ revision: json_get(ui, "/revision"), total: json_get(ui, "/total") }"#,
        )
    } else {
        (
            r#"{ "include_typescript": true, "limit": 10 }"#,
            "Use the names and argument types returned by search for this backend.",
            "return await voxy.search({ limit: 10 });",
            r#"let catalog = mcp_search("")
{ catalog_json: catalog }"#,
        )
    };
    format!(
        r#"# Voxy MCP Code Mode

Backend tools wrapped: **{}** across domains: `{dom_list}`.

## 1. Progressive Discovery (`voxy_code_search`)

```json
{search}
```

## 2. Multi-Step Execution (`voxy_code_execute`)

{context}

### Async TypeScript / JavaScript (`language: "typescript"`, default)

```ts
{ts}
```

### In-Process Embedded Rush (`language: "rush"`)

```rush
// @rush
{rush}
```
"#,
        tools.len()
    )
}

fn parse_search_tool_args(args: &Value) -> Result<SearchOptions, String> {
    let query = args
        .get("query")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let domain = args
        .get("domain")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(20, |n| usize::try_from(n).unwrap_or(20).clamp(1, 100));
    Ok(SearchOptions {
        query,
        domain,
        read_only_only: args
            .get("read_only_only")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        include_schemas: args
            .get("include_schemas")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        include_typescript: args
            .get("include_typescript")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        include_rush: args
            .get("include_rush")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        limit,
    })
}

fn parse_execute_tool_args(args: &Value) -> Result<ExecuteOptions, String> {
    let code = args
        .get("code")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing required string `code`".to_owned())?
        .to_owned();
    let language = match args.get("language").and_then(Value::as_str) {
        None | Some("auto") => CodeLanguage::Auto,
        Some("typescript" | "ts") => CodeLanguage::Typescript,
        Some("javascript" | "js") => CodeLanguage::Javascript,
        Some("rush") => CodeLanguage::Rush,
        Some(other) => {
            return Err(format!(
                "unsupported `language` `{other}`; expected auto|typescript|javascript|rush"
            ));
        }
    };
    let input = args.get("input").cloned().unwrap_or_else(|| json!({}));
    if !input.is_object() {
        return Err("`input` must be a JSON object when provided".to_owned());
    }
    let timeout_ms = args
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(CODE_MODE_DEFAULT_TIMEOUT_MS)
        .clamp(100, CODE_MODE_MAX_TIMEOUT_MS);
    let max_tool_calls = args.get("max_tool_calls").and_then(Value::as_u64).map_or(
        CODE_MODE_DEFAULT_TOOL_CALLS,
        |n| {
            usize::try_from(n)
                .unwrap_or(CODE_MODE_MAX_TOOL_CALLS)
                .clamp(1, CODE_MODE_MAX_TOOL_CALLS)
        },
    );
    Ok(ExecuteOptions {
        code,
        language,
        input,
        timeout_ms,
        max_tool_calls,
        read_only: args
            .get("read_only")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        forward_attachments: args
            .get("forward_attachments")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    })
}

fn build_codemode_tools(backend_tools: &[ToolDef]) -> Vec<ToolDef> {
    let mut domains = BTreeSet::new();
    for t in backend_tools {
        domains.insert(infer_tool_domain(&t.name));
    }
    let domain_list = domains.into_iter().collect::<Vec<_>>().join(", ");
    vec![
        ToolDef {
            name: "voxy_code_search".to_owned(),
            title: Some("Search Voxy Capabilities & SDK Types".to_owned()),
            description: format!(
                "Progressive discovery over {} backend Voxy MCP tools (domains: {domain_list}), resources, and TypeScript/Rush SDK declarations.",
                backend_tools.len()
            ),
            input_schema: json!({
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "query": { "type": "string", "maxLength": CODE_MODE_MAX_QUERY_CHARS, "description": "Space-separated keywords matched against tool names, domains, and descriptions." },
                    "domain": { "type": "string", "description": "Optional domain filter (e.g. project, assets, scene, prefabs, play, ui, world, package, render, model, street)." },
                    "read_only_only": { "type": "boolean", "default": false },
                    "include_schemas": { "type": "boolean", "default": false },
                    "include_typescript": { "type": "boolean", "default": true },
                    "include_rush": { "type": "boolean", "default": false },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 }
                }
            }),
            output_schema: Some(json!({
                "type": "object",
                "required": ["total_tools", "total_matches", "returned", "domains", "tools"],
                "properties": {
                    "total_tools": { "type": "integer" },
                    "total_matches": { "type": "integer" },
                    "returned": { "type": "integer" },
                    "domains": { "type": "array", "items": { "type": "string" } },
                    "tools": { "type": "array", "items": { "type": "object" } },
                    "typescript": { "type": ["string", "null"] },
                    "rush_guide": { "type": ["string", "null"] },
                    "resources": { "type": "array", "items": { "type": "object" } },
                    "resource_templates": { "type": "array", "items": { "type": "object" } }
                }
            })),
            annotations: Some(ToolAnnotations {
                read_only_hint: Some(true),
                destructive_hint: Some(false),
                idempotent_hint: Some(true),
                open_world_hint: Some(false),
            }),
        },
        build_execute_tool_def(),
    ]
}

fn build_execute_tool_def() -> ToolDef {
    ToolDef {
        name: "voxy_code_execute".to_owned(),
        title: Some("Execute Voxy Code Mode Script".to_owned()),
        description: "Run an async TypeScript/JavaScript (`tools.<name>(args)`, `voxy.call`, `voxy.stash`) or embedded Rush (`language: \"rush\"`, `mcp_call`) script in an isolated sandbox to chain multiple Voxy operations in one turn.".to_owned(),
        input_schema: json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["code"],
            "properties": {
                "code": { "type": "string", "maxLength": CODE_MODE_MAX_CODE_CHARS, "description": "Async TypeScript/JavaScript body (`return ...`) or Rush expression/program." },
                "language": { "type": "string", "enum": ["auto", "typescript", "javascript", "rush"], "default": "auto" },
                "input": { "type": "object", "description": "Read-only structured parameters exposed as `input` inside the sandbox." },
                "timeout_ms": { "type": "integer", "minimum": 100, "maximum": CODE_MODE_MAX_TIMEOUT_MS, "default": CODE_MODE_DEFAULT_TIMEOUT_MS },
                "max_tool_calls": { "type": "integer", "minimum": 1, "maximum": CODE_MODE_MAX_TOOL_CALLS, "default": CODE_MODE_DEFAULT_TOOL_CALLS },
                "read_only": { "type": "boolean", "default": false, "description": "When true, blocks non-readOnly tools and session stash writes." },
                "forward_attachments": { "type": "boolean", "default": true, "description": "Forward PNG/binary ContentBlocks produced by called tools onto this CallToolResult." }
            }
        }),
        output_schema: Some(json!({
            "type": "object",
            "required": ["language", "result", "logs", "logs_truncated", "tool_calls", "attachments", "duration_ms"],
            "properties": {
                "language": { "type": "string" },
                "result": {},
                "logs": { "type": "array", "items": { "type": "string" } },
                "logs_truncated": { "type": "boolean" },
                "tool_calls": { "type": "array", "items": { "type": "object" } },
                "attachments": { "type": "array", "items": { "type": "object" } },
                "duration_ms": { "type": "integer" }
            }
        })),
        annotations: Some(ToolAnnotations {
            read_only_hint: Some(false),
            destructive_hint: Some(false),
            idempotent_hint: Some(false),
            open_world_hint: Some(false),
        }),
    }
}
