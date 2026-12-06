# Voxy MCP, Code Mode & OpenCLI

Voxy provides a unified, zero-`unsafe` MCP (`2025-11-25` / `2025-06-18`) + **Code Mode** + **OpenCLI (`1.0.0-alpha.16`)** stack across all four servers and the unified `voxy` binary.

## 1. MCP Servers & Protocol Support

All Voxy MCP servers share `crates/voxy_mcp`:
- **Protocol versions**: `"2025-11-25"`, `"2025-06-18"`, `"2025-03-26"`, `"2024-11-05"`.
- **Transports**: `stdio` (default) and loopback-only `Streamable HTTP` (`--http 127.0.0.1:<port>` or `--http-port <port>`) with `Mcp-Session-Id`, SSE `Last-Event-ID` replay, LRU idle-session eviction, and JSON-RPC 2.0 batch request support (`1..=64` items).
- **Servers**:
  1. `voxy_mcp` (`voxy-engine`): 39 tools across `project`, `assets` (including persistent `.import.json` sidecar settings), `scene` (all 30 component schemas + undo/redo/save/autosave recovery), `prefabs` (create, instantiate, revert, apply), `play` (`HeadlessGame`), `package` (`.voxypkg`), and `render` (`viewport_render_offscreen`, `editor_window_status`, `editor_window_capture`, `editor_window_command` including `apply_prefab` and `toggle_profiler`).
  2. `scene_mcp` (`voxy-scene`): project scene authoring & offscreen preview MCP.
  3. `model_mcp` (`voxy-models`): body & surface-film parameters, live frame measurements, `film_state_request`/`film_state_get`, and live GPU viewer framebuffer capture (`viewer_capture_request`/`viewer_capture_get` for `surface_film` and `female_motion`).
  4. `street_mcp` (`voxy-street`): interactive warm `street_walk` session with structured telemetry, captures, and motion frequency analysis.

## 2. Code Mode (`--codemode` / `VOXY_MCP_CODEMODE=1`)

Passing `--codemode` wraps any `McpHandler` in `voxy_mcp::CodeModeHandler`, replacing full upfront tool schemas with two progressive meta-tools:
- `voxy_code_search`: keyword + domain + `read_only_only` search with optional `.d.ts` TypeScript declarations and Rush SDK guide.
- `voxy_code_execute`: executes multi-step scripts with call budgets (`max_tool_calls`), wall-clock timeouts (`timeout_ms`), `read_only` enforcement, `SessionStash` (`voxy.stash` / `stash_put`), and attachment forwarding:
  - **TypeScript / JavaScript (`language: "typescript"` / `"javascript"` / `"auto"`)**: isolated disposable `node --permission --max-old-space-size=128` subprocess + `node:vm` context (`codeGeneration: { strings: false, wasm: false }`) with guest-realm API construction and `node:module.stripTypeScriptTypes`.
  - **Embedded Rush (`language: "rush"`)**: zero-subprocess in-process `themoretheless-tokenizer-rush` VM with `ExecutionLimits`, `CancellationToken`, native `input` record binding, `mcp_call`, `json_get`/`json_num`/`json_bool`/`json_len`, and `stash_*`.
- **Code Mode Resources & Prompt**: `codemode://guide`, `codemode://types.d.ts`, `codemode://rush-sdk.r`, and `codemode_workflow`.

## 3. Unified `voxy` OpenCLI Binary & Adapter Pack

Build and run `voxy` (`crates/voxy_editor/src/bin/voxy.rs`):

```bash
cargo build --release -p voxy_editor --bin voxy --bin voxy_mcp --bin voxy_editor
target/release/voxy spec -o integrations/opencli/opencli.json
target/release/voxy tools --dts
target/release/voxy call project_validate --project examples/img2voxy-airpods-pro-3-final
target/release/voxy codemode --lang rush -e 'let s = mcp_call("component_schemas", "{}"); { schemas: json_num(s, "/count") }'
```

TypeScript adapters for `@jackwener/opencli` live in `integrations/opencli/clis/voxy/` alongside the generated `integrations/opencli/opencli.json` manifest.
