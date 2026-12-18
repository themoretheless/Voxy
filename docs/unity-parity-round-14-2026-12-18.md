# Unity parity, раунд 14: web particle textures/trails, NavMeshBuildSettings/link data, particle simulation space

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-13-2026-12-18.md](unity-parity-round-13-2026-12-18.md).
MCP-каталог остаётся **109** (новых authored-схем нет).

## Web: textured particles и trails

- `project_game/particle_cpu.rs`: shared `project_point`; `trail_quads`
  (соседние точки strip → ориентированные tapered quads, average width/color,
  average-depth far→near sort, cull behind/offscreen/zero-length/width/single
  point), `textured_batches` (`sprite_frame` UV + `particle_texture` ключи,
  far→near, contiguous same-texture coalescing; mixed untextured billboards
  остаются в depth order как `None` + full UV), `overlay_batches`. Untextured
  systems без trails дают прежний single mesh bit-for-bit; trails идут перед
  sprites. `authored_texture_keys`/`preload_texture_keys` (включая hidden
  emitters и live/retired system keys).
- `game_ui.rs`: `load_ui_image_assets` preload'ит particle keys в общий UI
  image asset map (те же 64-texture/mip byte budgets, missing skipped);
  `Display::update` загружает particle textures в shared `image_textures`;
  `ParticleDraw { texture, geometry }`, `Display::append` резолвит ключ через
  cache → missing/None = white fallback с UV/tint/rotation. Порядок: panels →
  particle batches (trails first) → UI images → text. Reload/device-recovery
  следует UI пути.
- 24 web host-теста (+7), wasm check/clippy OK, depgraph budget OK. Chrome E2E
  WebGL/WebGPU: 6 сценариев (legacy pixel-identical, 2×1 atlas UV switch,
  trail bbox/taper/colors, missing texture = legacy, trail+near textured
  cover, reload preload).
- Ограничения: web mesh renderer всё ещё TODO; particle textures делят
  бюджет с UI images (проект на старом UI-only лимите может не загрузиться);
  wasm upload/append покрыт E2E, не host-тестом.

## Навигация: NavMeshBuildSettings и NavLinkData

- `NavGroupElement` новые serde-default поля: `ledge_drop_height` 0..100,
  `max_jump_across_distance` 0..100, `min_region_area` 0..1e6,
  `override_voxel_size`/`voxel_size` (default 1/6; 0.01..10),
  `override_tile_size`/`tile_size` (default 256; 1..1024), `max_job_workers`
  0..64, `build_height_mesh`. Импlemented `Default`; новые поля omit при
  default → legacy group JSON байт-идентичен.
- `min_region_area` реально работает: после walkability/clearance/radius/
  bounds/obstacle/area-filter 4-neighbour BFS компоненты; area = cells*cell²;
  компонент блокируется при `area < min_region_area` (strict), включая
  start/goal; 0 пропускает проход (legacy exact).
- `ledge_drop_height`/`max_jump_across_distance` реально меняют connectivity
  в `voxy_navigation::HeightfieldNavGrid::set_connectivity_limits`: adjacency
  descending drop ≤ ledge; jump edges между standable cells в пределах
  distance (cost = horizontal cells distance, target passes step/slope или
  ledge rule; intermediate blocked cells bridged). Default 0 = legacy A* exact.
- `override_voxel_size/voxel_size`, `override_tile_size/tile_size`,
  `max_job_workers`, `build_height_mesh` — validated/hashed metadata (sampled
  grid использует cell_size; tiling/worker/height-mesh не применяются).
- `NavLinkElement` новые поля: `width` 0..100 (validated/fingerprinted
  metadata; grid links — exact cell pairs), `area: Option<String>` (активный
  NavAreaElement; link cost = `link.cost * area_effective_cost` с учётом
  destination cost_overrides; clamp ≥1.0; area_filter cells не гейтит links),
  `agent_group: Option<String>` (активный NavGroupElement; link применяется
  только когда destination резолвится в этот group; `add_authored_links_for_group`,
  legacy `add_authored_links` пропускает group-gated links). Валидация
  ссылок для active+inactive, unknown/inactive → ошибки. `Copy` убран;
  legacy JSON байт-идентичен. Fingerprint v5 → **v6** (новые поля).
- `crates/voxy_editor/src/navigation_authoring.rs` labels; обновлены literals
  в navmesh_overlay и authored_nav_links example. 9 новых nav-тестов:
  group defaults/validation/legacy serde, link fields/validation, region
  pruning, ledge drop, jump, area cost+overrides+clamp, agent-group gating/
  cache key, fingerprint. `voxy_navigation` 46, navigation gameplay 128.
- Ограничения: width metadata-only; voxel/tile/workers/height mesh metadata;
  region pruning 4-neighbour strict; jump игнорирует промежуточные blockers в
  пределах distance; link area cost min 1.0; area_filter links не гейтит;
  fingerprint v6 форсирует rebuild при upgrade.

## Частицы: simulation_space Local/World

- `ParticleEmitter3D.simulation_space: ParticleSimulationSpace3D { World
  (default), Local }`, serde snake_case; World omit в JSON → legacy байт-
  идентичен. `EmitterState.local_world` хранит last-followed emitter world
  transform; каждый advance применяет delta `current * previous⁻¹` к
  существующим частицам (и trail истории) до интеграции; новые spawn'ы уже в
  текущем world frame. Local spawns трансформируют shape offsets и emission
  directions через world matrix (тот же RNG порядок/draws); anchors (emitter
  origin, parent particle world position для sub-emitters/triggers) —
  world-space.
- Semantics: full affine delta — translation, rotation (orbits offsets,
  rotates velocity), uniform/non-uniform scale (stretch offsets/velocities;
  lifetime/age/size/color не меняются). World-стадии (gravity, module forces,
  external forces, Collider, WorldCollision, triggers, curves/BySpeed) идут
  на current world позициях. `InheritVelocity`/`LifetimeByEmitterSpeed`
  измеряют world origin delta; InheritVelocity добавляет world velocity поверх
  following (документировано). Following работает даже при dt=0 и
  simulation_speed=0; paused шаги ничего не делают (delta применяется при
  следующем unpaused); prewarm фиксирует transform; singular previous →
  translation-only; non-finite dropped. `clear()` сбрасывает tracking;
  удалённые emitters перестают following. `burst()`/`sync` reactivation
  догоняют pending delta. Trails следуют тем же delta.
- 16 новых тестов (translation, rotation orbit+velocity, scale, singular,
  disabled follow, first-step/teleport/pause/clear, speed0, reactivation,
  trails, prewarm==manual, burst catch-up, space-switch rebasing, gravity
  after rotation, world collision, sub-emitter anchor). particle_3d 182 (+16),
  gameplay 1320. Документ `trails.rs` исправлен (web теперь consumer).
- Ограничения: world-stage силы не вращаются в local frame (применяются в
  world); InheritVelocity docs caveat; non-uniform scale affine stretch;
  emitters removed stop following.

## Проверка

- `cargo test -p voxy_web --lib` — 24 passed; wasm check OK.
- `cargo test -p voxy_gameplay --lib` — 1320 passed; `voxy_navigation` 46.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7396 passed, 0 failed,
  433 ignored**. Навигация под line budget разбита на
  `navigation/{link.rs,region.rs,route.rs}`.
