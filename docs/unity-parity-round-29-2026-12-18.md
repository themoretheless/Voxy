# Unity parity, раунд 29: NavMesh auto-bake из grid, AudioReverbFilter presets

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-28-2026-12-18.md](unity-parity-round-28-2026-12-18.md).
MCP-каталог остаётся **115** (новых authored-схем нет; bake — API-only).

## Навигация: SceneNavMesh auto-bake

- Новый API-only `NavMeshBakeSettings { navigation: SceneNavigationSettings,
  agent_radius: f32 (0.05..=10, default0.5), agent_height: f32 (0.5..=10,
  default2.0), max_polygons: usize (1..=256, default256) }` (`new(navigation)`,
  valid, voxel_size==cell_size, MIN/MAX/DEFAULT константы); `NavMeshBakeMetadata
  { navigation, agent_radius, agent_height, agent_group, max_polygons,
  walkable_cells, rectangles, risers, polygon_count, fingerprint:[u8;32] }`.
- `SceneNavMesh::bake(scene, settings, max_cells, collider_capacity, budget)` и
  `bake_with_group(...)`; `is_baked()`, `bake_metadata()`. Новые ошибки
  `InvalidNavMeshBake`, `NavMeshBakeCapacity`, `EmptyNavMeshBake`.
  Экспорт `NavMeshBakeSettings`, `NavMeshBakeMetadata` из voxy_gameplay.
- Алгоритм: `SceneNavigationGrid::build_configured` (floor/headroom raycasts,
  bounds, obstacles carving, area costs, agent-radius lattice inflation,
  min_region_area, group overrides; agent_height поднимает min_clearance) →
  greedy horizontal runs (split at area boundaries/step/affine breaks) + vertical
  merge с least-squares plane fit (`FIT_TOLERANCE=2.5e-4`); плоские floors
  остаются flat, линейные ramps — наклонные planar quads. T-junction conforming
  + mixed-step boundary splitting, пока каждая общая граница не станет полным
  ребром обеих сторон с uniform cell-pair mask. Elevation transitions получают
  vertical riser quad/triangle, routing через обычные shared-edge NavMesh portals;
  crossing boundary profiles → InvalidNavMeshBake. Area labels/costs из
  containing area (runs split); obstacle carving уже удалил cells; endpoint
  obstacle rejection сохранён. Deterministic; fingerprint = blake3 effective
  settings + geometry/areas/costs. Authored NavPolygonElement/NavMeshLinkElement/
  grid NavLinkElement игнорируются; baked link_count=0; NavigationFingerprint
  не меняется.
- `SceneNavMesh::build` (authored) не тронут; `bake: None`. `bake.rs` 1163 prod,
  `bake/tests.rs` 1178 (22 теста): flat room, multi-rectangle, walls/collider
  corridors, agent radius clearance (0.5 pass vs 1.0 unreachable), raised floor,
  step riser (path [0,2,1], 4 waypoints, risers=1; unclimbable → Unreachable),
  ramp (tilted quad; strict step limit → unreachable), bake_with_group,
  obstacles carve/endpoints, areas/costs/overrides/filters, bounds, islands,
  determinism/fingerprint, max_polygons/invalid settings/max_cells, empty scenes,
  authored polygons ignored, follower over baked route, dynamic fingerprint
  unchanged, randomized 5×4 heightfield grid-vs-portal connectivity exact.
  navigation 151, navmesh 46, gameplay 1697 temp.
- Ограничения: нет runtime/editor интеграции (NavigationRuntime/
  prepare_npc_routes_with_resolver по-прежнему authored/grid; нет settings
  component/inspector/overlay/MCP schema; хосты вызывают bake* и используют
  find_path*/waypoints*/path_status/sample_position/raycast + NpcRoute/
  NavigationFollower::from_route). Grid-only connectivity: max_jump_across_distance
  и one-way ledge_drop_height не дают polygon portals. Crossing boundary
  profiles → ошибка; raycast остаётся straight-segment planar coverage. Region
  explicit (нет AABB-from-colliders/NavMeshData pipeline).

## Аудио: AudioReverbFilter presets

- `AudioReverbFilter.preset: Option<AudioReverbPreset>` (тот же 24-вариантный enum
  из round27) serde default skip None; legacy JSON остаётся 13 полей без изменений
  байт-формы. Custom deserializer: preset-only `{"preset":"cave"}` заполняет
  omitted raw поля из preset row; explicit raw рядом с preset хранится и
  игнорируется; без preset legacy требует все 13 raw полей; unknown fields/
  preset/case reject.
- `from_preset`, `effective`, `resolved`; `valid()` валидирует effective
  descriptor (raw validation — `valid_raw()`); `settings()` использует
  effective. Таблица из 24 строк (Microsoft dsound.h I3DL2 anchors):
  decay_time=flDecayTime, decay_hf_ratio=flDecayHFRatio, room=clamp01(ln(
  decayTime/0.1)/ln200), room_hf=clamp01(−lRoomHF/6000), reflections_level=
  clamp01(10^(lReflections/2000)), reverb_level=clamp01(0.63·10^((lRoom+
  lReverb)/2000)), delays напрямую, diffusion=flDiffusion/100, density=flDensity,
  hf_ref=5000, lf_ref=250, dry=1.0; rounded 3 decimals. Default = legacy dry
  bypass; остальные non-bypass.
- Extraction/runtime/checkpoint: source_filter_settings использует effective
  settings; preset switch retunes in place (cursor unchanged); Default → bypass
  без restart. Checkpoint wire хранит только effective settings (preset не
  сериализуется; validation уже покрывает); shape не менялся.
- Schema `game.audio-reverb-filter.v1` summary + sample `{"preset":"cave"}`;
  catalog 115. 6 новых тестов: mapping finite/unique/in-range 44.1–192k,
  precedence/serde legacy roundtrip/errors, extraction effective/invalid raw,
  runtime preset switch, checkpoint roundtrip/tamper, schema preset-only/
  capture-reload. gameplay 1680, editor 826 temp, audio 113.
- Ограничения: approximation (не Unity bit-exact; I3DL2 → Voxy bounded comb/
  all-pass): room — log-compressed decay proxy, lRoom−1000 mB не мапится прямо;
  roomLF/roomRolloffFactor/Unity Off/User/Drugged/Dizzy/Psychotic не
  моделируются; lf_reference=250 (no LF branch); levels linear 0..1 не mB;
  presets dry=1.0, только underwater saturates reverb_level=1.0; table rounded.

## Проверка

- Temp: gameplay 1697/1680, editor 826, audio 113.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7873 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
