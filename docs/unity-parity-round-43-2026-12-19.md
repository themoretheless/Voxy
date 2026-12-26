# Unity parity, раунд 43: NavMeshBake element и host opt-in auto-bake

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-42-2026-12-19.md](unity-parity-round-42-2026-12-19.md).
MCP-каталог 119 → **120** схем (`game.nav-mesh-bake.v1`).

## Компонент NavMeshBakeElement

- Новый serde-компонент `NavMeshBakeElement` (`game.nav-mesh-bake.v1`,
  deny_unknown_fields): `navigation: SceneNavigationSettings` (получил
  Serialize/Deserialize; origin — 2-element JSON array, nested unknown denied),
  `agent_radius: f32` default0.5 (0.05..=10), `agent_height: f32` default2.0
  (0.5..=10, также sampled headroom), `max_polygons: usize` default256
  (1..=256), `agent_group: Option<String>` (omit None).
- Методы `new(navigation)`, `settings() -> NavMeshBakeSettings`, `valid()`,
  `active(scene) -> Result<Option<Self>, SceneNavigationError>`,
  `bake_mesh(scene, collider_capacity, budget)`.
- Scene-level checks в `validate_navigation_metadata`: поля validated on active
  и inactive; >1 active → новый `ConflictingNavMeshBake`; missing/inactive
  agent_group → existing UnknownNavGroup; invalid → новый
  `AuthoredNavMeshBake`; inactive is otherwise ignored (no bake).
- `voxy_navigation::NavMesh::polygon_vertices(index)` +
  `SceneNavMesh::polygon_vertices(index)` для overlay; `NavMeshBakeMetadata`
  derives serde (camelCase); `SceneNavigationSettings` serde; glam serde feature
  включён.

## Host opt-in

- `NavigationRuntime::from_scene_with_active_bake(scene, resolve, budget)`:
  один active элемент → `from_scene_with_bake(settings, agent_group)`; нет →
  exact legacy `from_scene`. `from_scene` сам остаётся legacy.
- `prepare_npc_routes_with_resolver` bake-aware: active element планирует
  NpcNavMeshDestination на baked mesh (authored polygons/links ignored), same
  baked-endpoint snap; legacy authored path unchanged. `validate_authoring_
  navmesh` validates baked mesh (when destination exists) вместо empty authored
  mesh error.
- Editor `play_session/navigation.rs` adopt (и checkpoint/portable restore) →
  `from_scene_with_active_bake`; `PlayNavigationDiagnostics` получил
  `navmesh_is_baked` + `bake_metadata` (defaulted, serialized; profiler row
  `Baked`); overlay при active bake рисует baked polygons, skips authored
  links, previews routes on baked mesh с snapped endpoints; fallback authored
  view. Inspector labels для 14 bake fields; schema entry/sample; catalog 120
  (mcp/mod.rs, schemas.rs, tools test counts).
- Native `runtime.rs` start и `runtime/checkpoint.rs` restore →
  `from_scene_with_active_bake` (restored graph re-derives bake settings).
  Web project_game startup → `from_scene_with_active_bake`; navigation_status
  JSON включает navmesh_is_baked/bake_metadata (wasm check).
- Schema summary: scene-scoped opt-in for auto-baked polygon navigation: один
  active component bakes from static colliders using region/floor band, agent
  radius/height, polygon budget, optional active NavGroup override; inactive/
  none = legacy authored routing; second active rejected. Sample 8×8 region,
  cell0.5, floor_y [-0.5,1.0], defaults, no group.
- Tests: gameplay 1866 (7 bake_element + 2 bake_tests: active-bake dispatch/
  legacy-exact/conflict/group, baked route prep ignoring authored polygons),
  editor 877 (adopt auto-bake + route destination, legacy authored-polygon
  unbaked, App-level baked Play route+follower, inactive bake legacy grid,
  invalid/missing-group/conflict/inactive-invalid Play rejection, baked
  checkpoint restore + post-restore rebake, overlay baked polygons+route
  preview, bake field labels; existing grid/polygon Play tests assert
  navmesh_is_baked false), native 162 (standalone baked runtime + checkpoint
  save/restore route/progress parity; in-memory reference-3d-action project
  injects bake component+NpcNavMeshDestination), voxy_navigation 46.
- Ограничения: прямой `from_scene` на сцене с bake element остаётся legacy
  authored routing (автодетекта нет; хосты используют from_scene_with_active_
  bake); authoring navmesh validation now runs bounded bake when active bake +
  destination (invalid/empty bake rejects editor open/preflight; bake без
  destination не bake'ится); overlay authoring-only (hidden в Play), previews
  authored scene bake, fallback authored on fail; web no checkpoint/browser E2E
  (wasm compile only); native test injects component into in-memory project;
  wasm clippy blocked pre-existing voxy_gpu_core/voxy_storage lints.

## Проверка

- Temp: gameplay1866, editor877, native162, navigation46; fmt/depgraph/
  boundaries/clippy OK; wasm check OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8216 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
