# Unity parity, раунд 45: world-space NavLinkElement на auto-baked navmesh

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-44-2026-12-19.md](unity-parity-round-44-2026-12-19.md).
MCP-каталог остаётся **120** (новых authored-схем нет).

## Baked navmesh: off-mesh links из NavLinkElement

- После построения baked polygons каждый active применимый `NavLinkElement`
  (world-space from/to/midpoint/cost/bidirectional/area/agent_group) резолвится
  в baked polygons: endpoints через тот же two-sample vertical snap, что и
  runtime baked endpoints (`SceneNavMesh::snap_baked_endpoint` → shared
  `snap_baked_point`): X/Z должны уже лежать над walkable polygon (≤1e-3
  horizontal drift), Y может отличаться от sampled floor на ≤ agent_height,
  затем floor elevation. Без horizontal nearest-polygon fallback.
- Midpoint = среднее snapped endpoints (waypoint-only, может быть off-mesh);
  `NavMeshLinkElement::midpoint` (ObjectId links) остаётся ignored. `cost`,
  `bidirectional`, `area` (умножает cost на active area cost, clamp 1.0),
  `agent_group` — как у grid links; group-gated link применяется только при
  совпадении группы bake; `width` остаётся metadata.
- Ошибки: endpoint вне walkable → `BakedNavLinkEndpoint`; обе endpoints на одном
  polygon → existing `AuthoredLink`; duplicate unordered pair → existing
  `DuplicateNavMeshLink`; >4 links incident к polygon → новый
  `BakedNavLinkCapacity` (core add_link capacity тоже map); descriptor/cost/
  area/group валидируются scene-wide заранее.
- `NavigationBakeMetadata.link_count` added (`serde(default)`); `bake_fingerprint`
  добавляет resolved links (from/to polygon indices, midpoint, cost,
  bidirectional); link-free bakes байт-идентичны round43; runtime fingerprint
  уже хешировал NavLinkElement (тесты). Authored `NavMeshLinkElement` (ObjectId)
  остаются ignored by bake (documented/tested вместе с world-space link);
  legacy `SceneNavMesh::build` не менялся.
- Новые файлы: `navigation/navmesh/bake/links.rs` (`resolve_baked_links`,
  `add_baked_links`), `bake/link_tests.rs` (10 тестов). Изменены bake.rs,
  navmesh.rs, query.rs, navigation.rs (2 error variants), dynamic.rs (+2 runtime
  tests), fingerprint.rs, bake_element.rs, lib.rs, mcp/schemas.rs summary.
- Tests: bake 39 (29+10: two-island bridge+midpoint, one-way, cost choice,
  area multiplier, endpoint snap/reject, same-poly/dedup/inactive/ignored
  NavMeshLink, 4-per-polygon capacity, bake_with_group gating, fingerprint
  determinism/changes); dynamic bake_tests 17 (link bridges islands via bake,
  link cost/add/remove rebuilds, invalid endpoint atomic error state/budget
  intact/restore Unchanged); navigation 179, gameplay 1895, editor 877, native
  162, voxy_navigation 46.
- Ограничения: vertical-only endpoint resolution (X/Z уже над walkable polygon;
  width не proximity threshold); midpoint derived (не authored); links не дают
  geometric coverage (raycast/sample_position/find_closest_edge их игнорируют);
  per-query cost_overrides не переписывают area-multiplied link cost; только
  per-polygon capacity (4), без global 256 cap; no jump/teleport motion
  synthesized; editor/native/web подхватывают ошибки существующим bake error
  plumbing.

## Проверка

- Temp: gameplay 1895, editor 877, native 162, navigation 46; clippy/fmt/wasm/
  depgraph/boundaries OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8245 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
