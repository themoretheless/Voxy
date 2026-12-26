//! Integration tests for Voxy MCP 2025-11-25 batching, Code Mode (TypeScript + Rush),
//! SessionStash, read-only & call-budget guards, and OpenCLI 1.0.0-alpha.16 spec synthesis.

use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use voxy_mcp::{
    CODEMODE_GUIDE_URI, CODEMODE_PROMPT_NAME, CODEMODE_RUSH_URI, CODEMODE_TYPES_URI,
    CallToolResult, CodeModeHandler, ContentBlock, DispatchOutcome, McpHandler,
    OPENCLI_SPEC_VERSION, OpenCliCommand, RequestContext, ResourceContents, ResourceDef, Router,
    RpcError, ServerConfig, ToolAnnotations, ToolDef, base64_decode, base64_encode,
    build_opencli_document,
};

#[derive(Debug, Default)]
struct MockEngine {
    counter: Mutex<i64>,
}

impl McpHandler for MockEngine {
    fn config(&self) -> ServerConfig {
        ServerConfig::new("mock-voxy", "0.1.0").with_instructions("Mock Voxy backend")
    }

    fn list_tools(&self) -> Vec<ToolDef> {
        let ro = ToolAnnotations {
            read_only_hint: Some(true),
            destructive_hint: Some(false),
            idempotent_hint: Some(true),
            open_world_hint: Some(false),
        };
        vec![
            ToolDef::new(
                "scene_get",
                "Read current scene objects and counter",
                json!({
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }),
            )
            .with_annotations(ro.clone()),
            ToolDef::new(
                "scene_add_delta",
                "Mutate scene counter by delta",
                json!({
                    "type": "object",
                    "required": ["delta"],
                    "properties": {
                        "delta": { "type": "integer", "description": "Signed increment" },
                        "mode": { "type": "string", "enum": ["fast", "exact"], "default": "exact" }
                    },
                    "additionalProperties": false
                }),
            ),
            ToolDef::new(
                "viewport_render_offscreen",
                "Render tiny PNG attachment",
                json!({
                    "type": "object",
                    "properties": { "width": { "type": "integer", "default": 64 } },
                    "additionalProperties": false
                }),
            )
            .with_annotations(ro),
        ]
    }

    fn call_tool(
        &self,
        _ctx: &RequestContext,
        name: &str,
        arguments: Value,
    ) -> Result<CallToolResult, String> {
        match name {
            "scene_get" => {
                let c = *self.counter.lock().unwrap();
                Ok(CallToolResult::structured(json!({
                    "counter": c,
                    "objects": [{ "id": "cam" }, { "id": "hero" }]
                })))
            }
            "scene_add_delta" => {
                let d = arguments
                    .get("delta")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| "missing delta".to_owned())?;
                let mut guard = self.counter.lock().unwrap();
                *guard += d;
                Ok(CallToolResult::structured(json!({ "counter": *guard })))
            }
            "viewport_render_offscreen" => {
                let fake_png = vec![137u8, 80, 78, 71, 13, 10, 26, 10];
                let b64 = base64_encode(&fake_png);
                let mut res =
                    CallToolResult::structured(json!({ "capture": "offscreen", "width": 64 }));
                res.content.push(ContentBlock::Image {
                    data: b64,
                    mime_type: "image/png".to_owned(),
                });
                Ok(res)
            }
            other => Err(format!("unknown tool {other}")),
        }
    }

    fn list_resources(&self) -> Vec<ResourceDef> {
        vec![ResourceDef {
            uri: "voxy://mock/info".to_owned(),
            name: "mock_info".to_owned(),
            title: None,
            description: Some("Mock info resource".to_owned()),
            mime_type: Some("application/json".to_owned()),
            size: None,
        }]
    }

    fn read_resource(
        &self,
        _ctx: &RequestContext,
        uri: &str,
    ) -> Result<Vec<ResourceContents>, RpcError> {
        if uri == "voxy://mock/info" {
            return Ok(vec![ResourceContents {
                uri: uri.to_owned(),
                mime_type: Some("application/json".to_owned()),
                text: Some("{\"engine\":\"voxy\"}".to_owned()),
                blob: None,
            }]);
        }
        Err(RpcError::resource_not_found(uri))
    }
}

#[test]
fn protocol_2025_11_25_and_jsonrpc_batch_dispatch_work() {
    let router = Router::new(Arc::new(MockEngine::default()));
    let init = router.dispatch_sync(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2025-11-25" }
    }));
    assert_eq!(init["result"]["protocolVersion"], "2025-11-25");

    let sink: Arc<dyn voxy_mcp::OutboundSink> = Arc::new(voxy_mcp::NoopSink);
    // Empty batch rejected with -32600
    let DispatchOutcome::Reply(empty_err) = router.dispatch(&json!([]), &sink) else {
        panic!("expected error response for empty batch");
    };
    assert_eq!(empty_err["error"]["code"], -32600);

    // Notification-only batch returns None
    let notif_only = router.dispatch(
        &json!([{ "jsonrpc": "2.0", "method": "notifications/initialized" }]),
        &sink,
    );
    assert!(matches!(notif_only, DispatchOutcome::None));

    // Mixed batch returns array of responses for request items only
    let DispatchOutcome::Reply(batch_res) = router.dispatch(
        &json!([
            { "jsonrpc": "2.0", "id": 10, "method": "ping" },
            { "jsonrpc": "2.0", "method": "notifications/initialized" },
            { "jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": { "name": "scene_add_delta", "arguments": { "delta": 5 } } }
        ]),
        &sink,
    ) else {
        panic!("expected batch response array");
    };
    let arr = batch_res.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["id"], 10);
    assert_eq!(arr[1]["id"], 11);
    assert_eq!(arr[1]["result"]["structuredContent"]["counter"], 5);
}

#[test]
fn codemode_search_resources_typescript_and_rush_sandboxes_work() {
    let backend = Arc::new(MockEngine::default());
    let cm = Arc::new(CodeModeHandler::new(backend));
    let router = Router::new(cm);

    let _ = router.dispatch_sync(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2025-11-25" }
    }));

    // Only the 2 Code Mode meta-tools are exposed on tools/list
    let listed =
        router.dispatch_sync(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    let tool_names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(tool_names, vec!["voxy_code_search", "voxy_code_execute"]);

    // Resources & prompt
    for uri in [
        CODEMODE_GUIDE_URI,
        CODEMODE_TYPES_URI,
        CODEMODE_RUSH_URI,
        "voxy://mock/info",
    ] {
        let r = router.dispatch_sync(&json!({
            "jsonrpc": "2.0", "id": 3, "method": "resources/read", "params": { "uri": uri }
        }));
        assert!(r.get("error").is_none(), "failed reading {uri}: {r}");
    }
    let p = router.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 4, "method": "prompts/get",
        "params": { "name": CODEMODE_PROMPT_NAME, "arguments": { "goal": "test" } }
    }));
    assert!(
        p["result"]["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains("voxy_code_search")
    );

    // voxy_code_search with TypeScript + Rush guides
    let search = router.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 5, "method": "tools/call",
        "params": {
            "name": "voxy_code_search",
            "arguments": { "domain": "scene", "include_typescript": true, "include_rush": true }
        }
    }));
    let sc = &search["result"]["structuredContent"];
    assert_eq!(sc["total_matches"], 2);
    assert!(
        sc["typescript"]
            .as_str()
            .unwrap()
            .contains("function scene_add_delta")
    );
    assert!(sc["rush_guide"].as_str().unwrap().contains("scene_get"));

    // Execute TypeScript script with type annotations, stash write, resource read, and attachment forwarding
    let ts_code = r#"
        const step: number = (input.step as number) ?? 7;
        await tools.scene_add_delta({ delta: step });
        const cur = await tools.scene_get();
        const info = await voxy.readResource<{ engine: string }>("voxy://mock/info");
        await voxy.stash.put("saved.counter", { value: cur.counter, engine: info.engine });
        const snap = await voxy.callWithAttachments("viewport_render_offscreen", { width: 64 });
        console.log("rendered bytes", snap.attachments[0]?.byte_length);
        return {
            counter: cur.counter,
            objects: (cur.objects as Array<{ id: string }>).length,
            hasProcess: typeof (globalThis as Record<string, unknown>).process !== "undefined",
            attachmentCount: snap.attachments.length,
        };
    "#;
    let exec_ts = router.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 6, "method": "tools/call",
        "params": {
            "name": "voxy_code_execute",
            "arguments": { "code": ts_code, "language": "typescript", "input": { "step": 12 } }
        }
    }));
    assert_eq!(exec_ts["result"]["isError"], false, "{exec_ts}");
    let ts_out = &exec_ts["result"]["structuredContent"];
    assert_eq!(ts_out["language"], "typescript");
    assert_eq!(ts_out["result"]["counter"], 12);
    assert_eq!(ts_out["result"]["objects"], 2);
    assert_eq!(ts_out["result"]["hasProcess"], false);
    assert_eq!(ts_out["result"]["attachmentCount"], 1);
    assert_eq!(exec_ts["result"]["content"][1]["type"], "image");
    let png = base64_decode(exec_ts["result"]["content"][1]["data"].as_str().unwrap()).unwrap();
    assert_eq!(&png[..4], &[137, 80, 78, 71]);
}

#[test]
fn codemode_rush_sandbox_and_budget_guards_work() {
    let backend = Arc::new(MockEngine::default());
    let cm = Arc::new(CodeModeHandler::new(backend));
    cm.stash()
        .put("saved.counter", &json!({ "value": 12 }))
        .unwrap();
    let router = Router::new(cm);
    let _ = router.dispatch_sync(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2025-11-25" }
    }));
    let _ = router.dispatch_sync(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "voxy_code_execute",
            "arguments": { "code": "mcp_call(\"scene_add_delta\", \"{\\\"delta\\\": 12}\")", "language": "rush" }
        }
    }));

    let rush_code = r#"
        // @rush
        let stashed = stash_get("saved.counter")
        let prev = json_num(stashed, "/value")
        let updated = mcp_call("scene_add_delta", "{\"delta\": 8}")
        let now = json_num(updated, "/counter")
        log_msg("rush ran cleanly")
        { prev: prev, now: now, bonus: input.bonus }
    "#;
    let exec_rush = router.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": {
            "name": "voxy_code_execute",
            "arguments": { "code": rush_code, "input": { "bonus": 3 } }
        }
    }));
    assert_eq!(exec_rush["result"]["isError"], false, "{exec_rush}");
    let rush_out = &exec_rush["result"]["structuredContent"];
    assert_eq!(rush_out["language"], "rush");
    assert_eq!(rush_out["result"]["prev"], 12.0);
    assert_eq!(rush_out["result"]["now"], 20.0);
    assert_eq!(rush_out["result"]["bonus"], 3.0);

    // read_only blocks mutating tools AND stash writes in both runtimes
    let ro_block = router.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 8, "method": "tools/call",
        "params": {
            "name": "voxy_code_execute",
            "arguments": {
                "code": "mcp_call(\"scene_add_delta\", \"{\\\"delta\\\": 1}\")",
                "language": "rush",
                "read_only": true
            }
        }
    }));
    assert_eq!(ro_block["result"]["isError"], true);

    // max_tool_calls budget enforced
    let budget_block = router.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 9, "method": "tools/call",
        "params": {
            "name": "voxy_code_execute",
            "arguments": {
                "code": "await tools.scene_get(); await tools.scene_get(); return 1;",
                "language": "typescript",
                "max_tool_calls": 1
            }
        }
    }));
    assert_eq!(budget_block["result"]["isError"], true);
}

#[test]
fn opencli_spec_generation_is_deterministic_and_schema_complete() {
    let engine = MockEngine::default();
    let tools = engine.list_tools();
    let doc1 = build_opencli_document(
        "voxy",
        "Voxy CLI",
        "0.1.0",
        "desc",
        Vec::new(),
        vec![OpenCliCommand {
            name: "spec".to_owned(),
            ..OpenCliCommand::default()
        }],
        &tools,
    );
    let doc2 = build_opencli_document(
        "voxy",
        "Voxy CLI",
        "0.1.0",
        "desc",
        Vec::new(),
        vec![OpenCliCommand {
            name: "spec".to_owned(),
            ..OpenCliCommand::default()
        }],
        &tools,
    );
    assert_eq!(doc1.opencli_version, OPENCLI_SPEC_VERSION);
    assert_eq!(doc1, doc2);
    let rpc_group = doc1.commands.iter().find(|c| c.name == "rpc").unwrap();
    assert!(rpc_group.commands.iter().any(|d| d.name == "scene"));
    assert!(rpc_group.commands.iter().any(|d| d.name == "render"));
}

#[test]
fn codemode_typescript_blocks_realm_constructor_escape_and_isolates_session_stashes() {
    let backend = Arc::new(MockEngine::default());
    let cm = Arc::new(CodeModeHandler::new(backend));
    let router_a = Router::new(Arc::clone(&cm));
    let router_b = Router::new(Arc::clone(&cm));
    for r in [&router_a, &router_b] {
        let _ = r.dispatch_sync(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-11-25" }
        }));
    }

    let escape_attempt = router_a.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {
            "name": "voxy_code_execute",
            "arguments": {
                "language": "typescript",
                "read_only": true,
                "code": "return voxy.constructor.constructor('return process')();"
            }
        }
    }));
    assert_eq!(
        escape_attempt["result"]["isError"], true,
        "{escape_attempt}"
    );

    let put_a = router_a.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": {
            "name": "voxy_code_execute",
            "arguments": {
                "language": "rush",
                "code": "stash_put(\"session.secret\", \"{\\\"owner\\\":\\\"A\\\"}\")"
            }
        }
    }));
    assert_eq!(put_a["result"]["isError"], false, "{put_a}");

    let get_b = router_b.dispatch_sync(&json!({
        "jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": {
            "name": "voxy_code_execute",
            "arguments": {
                "language": "rush",
                "code": "stash_get(\"session.secret\")"
            }
        }
    }));
    assert_eq!(get_b["result"]["isError"], false, "{get_b}");
    assert_eq!(get_b["result"]["structuredContent"]["result"], "null");
}
