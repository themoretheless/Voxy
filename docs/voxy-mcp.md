# Voxy MCP, Code Mode & OpenCLI

Voxy provides a unified, zero-`unsafe` MCP (`2025-11-25` / `2025-06-18`) + **Code Mode** + **OpenCLI (`1.0.0-alpha.16`)** stack across all four servers and the unified `voxy` binary.

## 1. MCP Servers & Protocol Support

All Voxy MCP servers share `crates/voxy_mcp`:
- **Protocol versions**: `"2025-11-25"`, `"2025-06-18"`, `"2025-03-26"`, `"2024-11-05"`.
- **Transports**: `stdio` (default) and loopback-only `Streamable HTTP` (`--http 127.0.0.1:<port>` or `--http-port <port>`) with `Mcp-Session-Id`, SSE `Last-Event-ID` replay, LRU idle-session eviction, and JSON-RPC 2.0 batch request support (`1..=64` items).
- **Servers**:
  1. `voxy_mcp` (`voxy-engine`): the complete live `tools/list` catalog (paginated; count is read from the server rather than duplicated here) across `project`, `assets` (including persistent `.import.json` sidecar settings), `scene` (all built-in component schemas, checked against [the reviewed ID snapshot](../tools/component_schema_ids.json), plus undo/redo/save/autosave recovery), `animation` (authored state-machine validate, layout, save and load), `prefabs` (create, instantiate, revert, apply), `play` (`HeadlessGame` ticks, input, snapshots, including manual UI text input/IME/caret, Shift/Ctrl modifiers and click-to-caret placement), `ui` (semantic inspect, edit and click plus live-editor status and commands), `package` (`.voxypkg`), `render` (`viewport_render_offscreen`, `editor_window_status`, `editor_window_capture`, `editor_window_command` including `apply_prefab` and `toggle_profiler`), and `world` (`world_create`, `world_open`, `world_inspect`, `world_edit`, `world_travel`, `world_save`, `world_close`, `world_profile`).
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

## 4. End-to-end author route checks

Build debug binaries and run the deterministic author-route suite (scratch copies of the reference project under a temp dir, no committed artifacts):

```bash
cargo build --locked -p voxy_editor --bin voxy_mcp --bin voxy --bin voxy_editor
python3 tools/component_schema_snapshot.py
python3 tools/test_author_routes.py --profile debug
python3 tools/test_ui_mcp.py --profile debug
python3 tools/test_voxy_mcp.py --profile debug
```

`test_author_routes.py` covers headless manual authoring (UI text edit, editable text input/caret/IME, Shift/Ctrl selection and clipboard, Shift+click, RTL/scrolled click-to-caret, Play keyboard/pointer input, pause/step stale checks, Play UI click/transition), component authoring (the complete schema ID snapshot), prefab override roundtrip, import settings, package export/play, OpenCLI/Code Mode routes, and a real live-editor window route (`editor_ui_inspect`/`editor_ui_action` press, replace/commit/cancel draft, drag, live `game_click`, `editor_window_command` play/pause/step/save/undo/redo/reload/capture, scripted `inspect.behavior_shortcut`/`inspect.mode` with `audio_reverb`/`audio_cone` toggles in Audio mode, plus OpenCLI `voxy editor`). Lighting color is scriptable through `inspect.lighting`, `color.preset.N` (5 presets) and `lighting.color.slider.N` (RGB sliders; press steps by 0.05), while RGB numeric fields remain at the existing indices. The live route needs a desktop session (or Xvfb on headless Linux); `test_voxy_mcp.py` covers stdio, Streamable HTTP, Code Mode + OpenCLI and (when `voxy_editor` is present, and not `--headless`) a live window capture. Headless Shift/Ctrl selection, clipboard shortcuts and click-to-caret are asserted by the script; real native-window key handling and a live gamepad/IME device remain manual checks.

Headless CI mode and Linux lane: both `test_voxy_mcp.py` and `test_author_routes.py` accept `--headless`. It never counts `live_editor` as passed — it prints `live_window NOT RUN` / `NOT RUN live_editor` and omits `voxy_editor` resolution — while `test_voxy_mcp.py --headless` additionally requires the `voxy` OpenCLI binary and fails if it is missing. In `.github/workflows/ci.yml`, the Linux `check` job runs `actions/setup-node@v4` with pinned Node `22.14.0`, a `node --version` / Node ≥ 22 preflight that exports `VOXY_NODE_BIN` from `command -v node`, builds `voxy_mcp` and `voxy` in debug, and runs the component-schema snapshot check, `test_voxy_mcp.py --profile debug --headless` and `test_author_routes.py --profile debug --headless` under Mesa software Vulkan (`WGPU_BACKEND: vulkan`, `LIBGL_ALWAYS_SOFTWARE=1`). After the 23 Dec 2026 CI fix this self-contained N-03 block runs immediately after `Lint workspace all targets` (before the long full-workspace `cargo test` step) under `xvfb-run` and `bash -euo pipefail -c`, with stdout/stderr teed (`pipefail`) to `target/mcp-ci/*.log` and uploaded even on failure. The live-editor route remains a separate desktop/Xvfb check (default runs of both scripts keep `live_editor` mandatory when requested); a non-run live window is never reported as passed.

Lighting validation: `scene_apply` rejects invalid `editor.light.v1` (zero/nonfinite direction, intensity outside 0..10, color outside 0..1) before commit; `project_validate` reports invalid lights additively through `lightIssue` while preserving existing report fields. Lighting RGB is exposed as `Color R`/`Color G`/`Color B` text fields in the editor (with or without a shadow map), and MCP `op:light` accepts an optional `color` (omitted → white).

Authoring validation: `scene_apply`, component mutation tools, prefab instance/override tools and undo/redo run the shared headless authoring validation before committing (undo/redo rejects targets that fail validation), so invalid camera, material, light, fog, shadow, retarget, animation/locomotion/foot-placement, character/physics, gameplay and navmesh descriptors are rejected without changing the scene revision or on-disk prefab/scene files. Raw `voxy check <scene.json>` (including prefab scenes outside a project) routes local objects and overrides through the same validation; project checks use the full project context. `project_validate` reuses the same validation and reports failures additively via `authoringIssue` (alongside existing `gameplayIssue`, `animationGraphIssue`, `lightIssue`; navmesh failures fold into those); `valid` is false whenever an issue is present, and the three reference projects report all issue fields as `null`. Invalid fog/shadow calibration values remain load errors (tool error) rather than structured report fields.

Reverb authoring: `game.audio-reverb.v1` now carries `damping` (0..1), `pre_delay` (0..0.25 s) and `falloff` (0..100 m) alongside room size/absorption/wet. Legacy documents without these fields load as `0` (undamped, zero pre-delay, inside-only zones); new editor components default to damping 0.25, pre-delay 0.02 s and falloff 2.0 m. The Mixer inspector exposes Pre-delay and Falloff after Damping (13 rows), and falloff blends derived wet reverb when the listener is outside every zone.

Audio source/listener authoring: `game.audio-source.v1` carries `reverb_send` (0..1, legacy/default 1.0; per-voice wet input, dry unchanged; exposed through generic Components); `game.audio-listener.v1` carries `temperature_c` (-50..60, default 20), `humidity_percent` (0..100, default 50) and `pressure_kpa` (50..110, default 101.325), which parameterize ISO 9613 air absorption and the speed of sound used for Doppler (defaults keep legacy 20 °C/50 %/101.325 kPa behavior). Both are validated through the shared authoring validation and load legacy `{}` descriptors with defaults; the Audio/Mixer inspector row indices are unchanged.

Audio mixer ducking: `game.audio-mixer-duck.v1` is a sidechain rule between two distinct active mixer groups (`source_group`, `target_group`): `amount` 0..1 (default 0.5) is the maximum attenuation, `attack_seconds`/`release_seconds` 0..5 (defaults 0.1/0.3) are linear envelope durations and `enabled` defaults to true. While the source group has at least one audible voice (live, unpaused and unmuted source routed to it or a descendant), the target group's effective gain is multiplied by `1 - amount` after authored/snapshot/runtime-trim gain and the target's descendants inherit the factor; the source group is unchanged and multiple ducks on one target multiply. At most 64 uniquely named descriptors are allowed; both referenced groups must be active and distinct even for inactive/disabled descriptors. Duck envelopes advance by `synchronize_at` elapsed seconds, are exposed via `mixer_duck_*` getters and travel in the optional `mixer_runtime` checkpoint wire (legacy duck-free wires are byte-identical).

2D triggers: `game.box-trigger-2d.v1` is an oriented trigger rectangle on a root node — the node's local `(x, y)` translation is the centre, X/Y scale multiplies `half_extents`, and Z rotation is the counter-clockwise angle in radians (same conventions as `game.rigid-body-2d.v1`); `enabled` defaults to true. `Scene2dTriggerTracker::update` reports `TriggerEvent` enter/exit transitions against active dynamic `RigidBody2D` body boxes only (static bodies excluded) using exact four-axis SAT (touching counts as overlap), exits before enters in `(trigger, collider)` order, with a `max_pairs` cap and durable `Scene2dTriggerCheckpoint` restore (absent/legacy state starts empty). Descriptors and transforms are validated even when inactive/disabled; a trigger node may not share a node with a 2D body. The tracker is API-only for now: hosts call `update` after `Scene2dPhysics::step` and dispatch events through their existing trigger path.

## Metal terrain profiling

Open a project and call `world_create` with seed 19 and radius 8. Call
`world_inspect` with `verify: true` to check the published terrain against a
full rebuild. Use the following arguments for `world_profile` on macOS.

```json
{"viewport":[1920,1080],"warmup":120,"frames":3600,"overview":true,"pipelined":true}
```

The default view follows the local camera. The optional overhead view rotates
over the full 17×17 window and requires width ≥ height. The default queue
waits for every submission. Pipelining allows two submissions in flight
and drains the queue between warmup and measurement. The benchmark includes
the initial fill and final drain of the measured queue.

- `offscreenFps` is completed frames divided by measured wall time.
- `completionIntervalMs` records elapsed time between observed completions.
- `submitAndWaitMs` records per-frame latency including camera update, queue
  time and the CPU wait. Overlapping latencies cannot be summed for throughput.
- `voxelGpuMs` contains pass timestamps. Check `gpuComplete` and the sample count.
- Upload, simulation, streaming and display are outside the measured loop.
  The color attachment is render-only. No screenshots are produced.

Run [the benchmark](../tools/benchmark_world_mcp.py) with `--overview --pipelined`
and `--output` pointing to a new JSONL file. Adding `--baseline` with the same
binary compares serial and pipelined runs in alternating order. Adding
`--edited` checks excavation, placement, eviction and return before measurement.
