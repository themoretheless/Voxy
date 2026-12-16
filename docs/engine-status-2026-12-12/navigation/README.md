# Dynamic navigation diagnostics and browser E2E

The dynamic world-space navigation runtime (`voxy_gameplay::NavigationRuntime`)
is wired into editor Play, native standalone/player and web `ProjectGame`.
This directory covers the user-facing diagnostics, the read-only MCP/OpenCLI
surface and the headless browser E2E for browser-side replanning.

## Editor Play diagnostics UI

Open the **Profiler** with `F3` while Play is running. The right-hand Profiler
page shows a Navigation section sourced from `PlayNavigationDiagnostics`:
It starts below the Play controls (Pause/Step buttons, Playing/Paused tick line
and selected-object translation block) and clips rows to the available height.

| Row | Value |
|---|---|
| `Navigation` | last successful refresh state (`idle` / `unchanged` / `rebuilt`) and revision |
| `Routes` | active route count and preserved routes from the last rebuild |
| `Replan` | recomputed route count from the last rebuild |
| `Refresh` | total refresh attempts and rejected refreshes |
| `Graph` | cached grid count and whether a polygon navmesh is active |
| `Removed` / `Unreach` | removed and unreachable route counts from the last rebuild |
| `Error` | last rejected refresh error, truncated for the panel |

The section appears only while Play is active and the snapshot carries
navigation diagnostics; after Stop or a scene transition the runtime is reset
and the section disappears. `ProfilerSnapshot.navigation` is serialized with
the rest of the live status receipt (`status.json`, field
`profiler.navigation`), so it is also visible through
`voxy://editor/live-status` and `editor_window_status`.

Headless editor tests validate both the data path
`App::play_navigation_diagnostics()` → `App::capture_profiler_snapshot()` and
the rendered Profiler labels (`rebuilt`, preserved/recomputed routes, rejected
refresh and error row, and absence after reset):

```sh
cargo test --locked -p voxy_editor --lib profiler_renders_live_navigation_diagnostics
cargo test --locked -p voxy_editor --lib navigation_tests
```

## Read-only MCP command and OpenCLI

Tool `editor_play_navigation` reads the live editor status receipt and returns
the current Play navigation diagnostics. It is annotated `readOnlyHint: true`,
`destructiveHint: false`, `idempotentHint: true` and `openWorldHint: false`.
Input is `{ "live_dir": "<optional explicit live bridge directory>" }`; when
omitted, the active MCP project root or `VOXY_EDITOR_LIVE_DIR` is used.

State gating:

- no live receipt at the directory → tool error (`no live voxy_editor window detected`);
- receipt older than the live bridge freshness window → tool error (`stale; window may be closed`);
- fresh editor in authoring mode → success with `playing: false`, `available: false`,
  `navigation: null`, `reason: "live editor is not in Play"`;
- older editor build that publishes no navigation diagnostics while playing →
  success with `playing: true`, `available: false`, `reason: "live editor did not publish Play navigation diagnostics"`;
- fresh Play session → `available: true` plus `navigation` (camelCase):
  `revision`, `lastState`, `refreshAttempts`, `rejectedRefreshes`, `routeCount`,
  `gridCount`, `hasNavmesh`, `preservedRoutes`, `recomputedRoutes`,
  `removedRoutes`, `unreachableRoutes`, `lastError`.

The response also includes `liveDir`, `fresh`, `playing`, `playPaused`,
`simulationTicks`, `frames`, `updatedAtUnixSeconds`, `projectPath` and
`scenePath`.

OpenCLI exposes the same command:

```sh
voxy editor navigation --project my_game
voxy editor navigation --live-dir /path/to/.voxy-editor-live
```

For a scripted live-window check, start Play in `voxy_editor` and read the
status receipt (or call `editor_play_navigation` through MCP). Tests:

```sh
cargo test --locked -p voxy_editor --lib play_navigation_command_is_read_only_and_gates_live_state
cargo test --locked -p voxy_editor --lib play_navigation_command
```

## Browser dynamic-navigation E2E

Fixture: `browser-navigation.vpak` contains a 5x2 grid floor, an NPC
`CharacterBody` with `NpcDestination` at `(0.5, 0.1, 0.5)` and goal
`(4.5, 0.5)`, plus a camera. The generated direct route is
`[(0.5,0.5), (1.5,0.5), (2.5,0.5), (3.5,0.5), (4.5,0.5)]`, matching the
editor/native grid fixtures (`navigation_tests` and
`play_navigation_replans_for_added_moved_and_removed_obstacles`).

Regenerate the project and package:

```sh
python3 docs/engine-status-2026-12-12/navigation/make_fixture.py
target/debug/voxy_editor --build-project \
  docs/engine-status-2026-12-12/navigation/project/project.voxy \
  docs/engine-status-2026-12-12/navigation/browser-navigation.vpak
```

The browser test uses the existing `project_navigation_*` wasm bindings:
`project_navigation_status`, `project_navigation_snapshot`, and the
runtime-obstacle automation helpers `project_navigation_add_obstacle`,
`project_navigation_move_obstacle`, `project_navigation_remove_obstacle` (for
E2E/automation; obstacles are ordinary `BoxCollider` nodes in the Play graph).
`project_navigation_snapshot` returns status plus active owner routes/positions
and current obstacle handles. The wasm status binding keeps snake_case keys
(`last_state`, `preserved_routes`, `recomputed_routes`, `refresh_attempts`,
`rejected_refreshes`, `removed_routes`, `unreachable_routes`, `last_error`);
editor/MCP diagnostics use camelCase. `web/tests/project-navigation.mjs` drives fixed
frames through the real `web/game.html` page and checks:

1. unchanged geometry: revision 0, `lastState: "unchanged"`, direct route;
2. obstacle added behind the moving NPC: revision 1, `preservedRoutes: 1`,
   `recomputedRoutes: 0`, route unchanged, NPC keeps progressing;
3. obstacle moved ahead onto the direct row: revision 2, `recomputedRoutes: 1`,
   detour route uses the back row and never intersects the obstacle;
4. obstacle moved to the back row: revision 3, direct route replanned;
5. obstacle removed: revision 4, `preservedRoutes: 1`, route unchanged;
6. NPC reaches the goal, route stays direct, and the published scene
   `game.npc-route.v1` component matches the snapshot at every stage.

Every stage also checks the separate `project_navigation_status` binding
matches the snapshot status and that `rejectedRefreshes == 0` and
`lastError == null`.

Run headless (Chrome Canary/Chrome/Edge, no main-screen window):

```sh
python3 tools/test_web_navigation.py \
  --output docs/engine-status-2026-12-12/navigation/evidence
```

The script discovers Chromium via `--browser`, `VOXY_WEB_BROWSER` or the usual
macOS Chrome/Edge locations, serves `web/pkg` and the fixture over localhost,
and runs the JS script on both WebGPU and WebGL unless `--backends` is given.
It writes per-backend `state.json`, `final.png`, logs and a combined
`summary.json`. WebGPU and WebGL runs must agree on ticks, statuses, routes,
obstacles and NPC positions (1e-4 tolerance), giving cross-backend
determinism; route semantics match the editor/native tests.

## Evidence and residuals

Recorded run (`evidence/summary.json`, Chrome Canary `161.0.8219.4`, headless,
`browser-navigation.vpak` SHA-256
`0db450b7dbd6220c5cae20913b187e2fb0112a8843d0dc32345eef6f76340ed5`, wasm
SHA-256 `74ecaa82e2341e5fa2eff0ae89b8b29b73858b336bded97d6f27070f812e4db0`):

- **WebGPU** (`BrowserWebGpu`) and **WebGL** (`Gl`) both passed at 119 ticks;
  `cross_backend_equal: true`.
- Initial route: `(0.5,0.5) → (1.5,0.5) → (2.5,0.5) → (3.5,0.5) → (4.5,0.5)`.
- Obstacle behind: revision 1, `preservedRoutes: 1`, route unchanged.
- Obstacle moved ahead: revision 2, detour
  `(1.5,0.5) → (1.5,1.5) → (2.5,1.5) → (3.5,1.5) → (4.5,0.5)`.
- Obstacle moved to back row: revision 3, direct
  `(1.5,0.5) → (2.5,0.5) → (3.5,0.5) → (4.5,0.5)`.
- Obstacle removed: revision 4, `preservedRoutes: 1`, route unchanged.
- Final NPC position on both backends: `(4.4667, 0.1, 0.5)` (goal cell 4.5).

Per-backend `state.json`, `test.log`, `browser.log` and `final.png` are stored
under `evidence/webgpu/` and `evidence/webgl/`. The fixture has no mesh/model
components, so `final.png` is a page-frame artifact only; navigation assertions
are state/route based.

Known limits:

- The Profiler section is only visible while F3 is active and only on the
  editor's native Play window; the live status receipt requires the window to
  be running and fresh (250 ms publish interval, 3 s freshness window).
- The MCP command reads the live editor receipt; it cannot read navigation
  diagnostics from a closed editor or a headless run that does not publish a
  live status.
- Browser obstacle helpers are automation bindings, not authored scene UI.
  They mutate the running Play scene only (not the project files) and simulate
  the same runtime static-obstacle path as authored edits/behaviours.
- Web E2E checks the direct `1.5..4.5` suffix after moving the obstacle to the
  back row because the NPC has already left cell 0; editor/native tests cover
  the full `0.5..4.5` direct route from the start cell.
