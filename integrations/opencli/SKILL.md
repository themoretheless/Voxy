---
name: voxy-codemode-opencli
description: Agent-first workflow for Voxy using MCP Code Mode (`voxy_code_search` + `voxy_code_execute`), the unified `voxy` OpenCLI binary, and `@jackwener/opencli` adapters (`voxy status|tools|exec|check|export|capture|editor|play`).
---

# Voxy MCP Code Mode & OpenCLI Guide

## 1. MCP Code Mode (`--codemode`)

Launch any Voxy MCP server with `--codemode` (or `VOXY_MCP_CODEMODE=1`) to collapse the 28-tool schema surface into two progressive meta-tools:

1. **`voxy_code_search`** — filter capabilities by keyword or domain (`project`, `assets`, `scene`, `prefabs`, `play`, `package`, `render`, `model`, `street`) and load compact TypeScript `.d.ts` or Rush SDK signatures on demand.
2. **`voxy_code_execute`** — execute a multi-step script in an isolated sandbox:
   - **Async TypeScript / JavaScript (`language: "typescript"`, default)**:
     ```ts
     const info = await tools.project_info();
     const scene = await tools.scene_get();
     await voxy.stash.put("scene.before", scene);
     return { project: info.name, objects: Array.isArray(scene.objects) ? scene.objects.length : 0 };
     ```
   - **Embedded Rush (`language: "rush"`, zero subprocess overhead)**:
     ```rush
     // @rush
     let scene = mcp_call("scene_get", "{}")
     let count = json_len(scene, "/objects")
     stash_put("scene_backup", scene)
     { objectCount: count }
     ```

## 2. Unified `voxy` OpenCLI Binary

Every `voxy` command emits deterministic JSON (`{ "ok": true, ... }` or `{ "ok": false, "error": { ... } }`):

```bash
# Generate OpenCLI 1.0.0-alpha.16 specification
voxy spec -o integrations/opencli/opencli.json

# Search tools and emit compact TypeScript SDK
voxy tools scene --dts

# Direct in-process MCP tool call with dot-path --set and attachment output
voxy call viewport_render_offscreen --project examples_project --set width=800 --set height=600 -o shot.png

# Schema-typed domain RPC wrapper
voxy rpc project validate --project examples_project

# Execute Code Mode script from CLI
voxy codemode --project examples_project -e 'const s = await tools.scene_get(); return { n: s.objects.length };'

# Validate, export (.voxypkg or .png), step HeadlessGame Play, or drive live voxy_editor
voxy check examples_project
voxy export examples_project -o dist/game.voxypkg
voxy play examples_project --ticks 120 --key KeyD
voxy editor status --project examples_project
voxy editor select hero_1 --project examples_project
voxy editor capture --project examples_project -o live.png
```

## 3. `@jackwener/opencli` Adapters

Link `integrations/opencli/clis/voxy` into `~/.opencli/clis/voxy` (or set `OPENCLI_CLI_DIR=integrations/opencli/clis`):

```bash
opencli voxy status examples_project -f json
opencli voxy tools scene --dts
opencli voxy exec --project examples_project -e 'return await tools.project_info();'
opencli voxy capture examples_project -o viewport.png
```
