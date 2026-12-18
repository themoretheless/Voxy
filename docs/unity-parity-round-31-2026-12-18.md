# Unity parity, раунд 31: mesh particles (editor), UiScroll elasticity

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-30-2026-12-18.md](unity-parity-round-30-2026-12-18.md).
MCP-каталог 115 → **116** схем (`game.particle-mesh-renderer-3d.v1`).

## Частицы: ParticleMeshRenderer3D

- Новый serde-компонент `ParticleMeshRenderer3D` (`game.particle-mesh-
  renderer-3d.v1`, deny_unknown_fields) на same-owner `ParticleEmitter3D`
  (ParticleRenderer3D опционален): `vertices: Vec<[f32;3]>` 3..=64, finite
  Euclidean |v|≤100; `triangles: Vec<[u32;3]>` 1..=128, in-range, area>1e-6;
  optional `uvs` len==vertices finite; no Default. Inactive descriptors
  валидируются; active budget `MAX_PARTICLE_MESH_RENDERERS=64`; шаблон на
  non-emitter node — metadata/build/sync error. `ParticleMeshRenderer3D::{valid,
  validate, to_mesh}`, `ParticleMesh3D::{from_renderer, vertices, triangles,
  uvs, transformed_vertices}`, `validate_particle_mesh_renderers`, constants
  MIN/MAX_PARTICLE_MESH_VERTICES/TRIANGLES/VERTEX_LENGTH/TRIANGLE_AREA/
  MAX_PARTICLE_MESH_RENDERERS, shared `project_particle_point`/`particle_render_color`.
- Runtime `ParticleSystem`: `particle_mesh_template(owner)`,
  `particle_mesh_for_particle(index)`, `particle_mesh_world_vertices(index)`,
  `particle_is_mesh(index)`, `has_mesh_particles()`. Template привязан к
  owning emitter; build/sync refresh; removal → legacy; retired emitter держит
  шаблон для живых частиц. `transformed_vertices = position + Rz(rotation) *
  (v * size)`; template units × live size; rotation radians CCW Z; z scaled.
  Emit/burst/spawn и parallel state (custom data/trails/triggers) не изменены.
  `has_textured_particles` игнорирует mesh emitters.
- Editor: `app/particle_mesh.rs` строит projected triangles через общий
  project_particle_point clip test; любой clipped/behind/nonfinite vertex
  отбрасывает треугольник; screen area ≤1e-4 px² skip. `SceneVertex` — logical
  px top-left, uv [0,0], particle colour (interp + lifetime fade) на всех
  углах (flat unlit, без normals); batch добавляется последним после trail/
  billboard batches; внутри сортировка общим ParticleSortItem (по умолчанию
  центр ndc.z far→near, index tie-break). Billboard/textured пути пропускают
  mesh particles; mesh-less untextured output bit-identical (tests).
- Native/web: mesh particles пропущены в billboard путях (native
  particle_sprites_for_system + particle_quad_batches; web billboards_for_system
  + textured_batches); web registry регистрирует schema codec. Native/web mesh
  rendering ещё не подключён (editor viewport — единственный renderer).
- Schema sample: `{"vertices":[[0,0,0],[0.5,0,0],[0,0.5,0]],
  "triangles":[[0,1,2]],"uvs":[[0,0],[1,0],[0,1]]}`; count 116 (mcp/schemas.rs/
  mod.rs/tools/docs). 8 gameplay + 7 editor + 2 native + 1 web tests:
  serde/validation bounds/degenerate/index/uv/ownership; template lookup/
  transform; editor positions/rotation/size/color/clipping/depth; legacy
  equality; host skip. gameplay 1710, editor 833, native 138, web 75 temp.
- Ограничения: native/web не рисуют mesh (только пропускают billboards);
  flat vertex-colour unlit; no normals; no mesh texture/UV sampling (uv [0,0]);
  no polygon clipping (per-triangle all-or-nothing); один mesh batch поверх
  sprite batches; размер только live particle.size (без end_size/clamps);
  шаблоны >64 verts/>128 tris rejected; no GPU instancing; no dedicated
  inspector UI.

## UI: UiScroll elasticity / overscroll springback

- `UiScroll.elasticity: f32` default 0.0 (opt-in; 0 = legacy exact), valid
  0..=1, serde skip0; `UI_SCROLL_MAX_OVERSCROLL = 100.0` (root export).
  Summary/sample (`elasticity: 0.5`); catalog 116 unchanged by this feature.
- Resistance: drag (`drag_scroll`) и wheel (`scroll_at`) инвертируют текущий
  elastic offset в unclamped target, добавляют delta и мапят
  `boundary + excess * elasticity` с cap ±100; sample-independent repeated
  events; elasticity 0 → legacy clamp path exact.
- Spring: fixed critically damped closed form ω=16 rad/s, displacement ε=0.05 px
  per axis; exact bound, без crossing/oscillation; input cap ±100. Inertia:
  crossing bound → boundary+excess*elasticity + spring initial velocity
  `velocity*elasticity` (0 при cap); elasticity0 coast zeroes velocity как
  раньше. Auto-seed: каждый tick interactive raycast-target elastic owners с
  offset вне bounds получают spring from rest (release без inertia, wheel,
  checkpoint-restored overscroll). New inputs clear coast/spring velocity;
  pointer press pauses spring while dragging; scrollbar/keyboard/page/
  scroll_into_view/scroll_owner legacy clamp (settle); elasticity→0 during
  spring snaps bounds. Checkpoint: offset/zoom only, transient spring не
  сохраняется; restored overscroll passes valid/prepare и пружинит на первом
  tick; snapshot_matches_layout accepts overscrolled offsets.
- API: `SceneUiRuntime::scroll_overscroll(&self, scene: &SceneGraph, owner) ->
  [f32;2]`, `is_scroll_overscrolled(scene, owner) -> bool` (нужен graph для
  bounds). Internal `ScrollMotionState{velocity,spring}` per owner; ui_runtime
  moved scroll_at/getters в scroll_inertia impl; tests moved в
  `scroll_inertia_tests.rs` (1090 lines, cfg(test)) — ui_runtime.rs <1500 prod.
- Hosts: native StandaloneRuntime::advance, editor GameUiInput::advance_replay/
  update_hover, web Display::update уже вызывают advance_scroll_inertia; no
  new calls. Editor host test play_tick_springs_back_after_elastic_overscroll;
  native_tick_springs_back_after_elastic_overscroll.
- 18 scroll_inertia тестов (7 legacy + 11 new): legacy exact/byte JSON,
  e=.25/1 drag scaling/cap, spring convergence/stops, wheel overscroll+unwind,
  inertia crossing, press/input reset, axis independence/diagonals, zero-range,
  invalid dt/determinism, checkpoint restore/spring, snapshot match/scroll_into_view/
  scrollbar reset. gameplay 1713, editor 827, native 137 temp.
- Ограничения: web no dedicated elasticity E2E (wasm-only; wiring inspected);
  overscroll только drag/wheel/coast; pointer press не snap'ит offset (pauses
  spring); fixed spring params; motion state dropped для owners вне
  interactive/raycast-target snapshot; authored overscroll >100 только
  spring уменьшает; checkpoint не сохраняет elasticity/motion;
  scroll_overscroll требует &SceneGraph.

## Проверка

- Temp: gameplay 1710/1713, editor 833/827, native 138/137, web 75.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7929 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
