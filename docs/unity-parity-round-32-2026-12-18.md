# Unity parity, раунд 32: native/web mesh particle rendering, UiControl slider direction

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-31-2026-12-18.md](unity-parity-round-31-2026-12-18.md).
MCP-каталог остаётся **116** (новых authored-схем нет).

## Частицы: mesh rendering в native и web

- Native: новый `render/particle_mesh.rs` (`particle_mesh_geometry(&ParticleSystem,
  Mat4, Vec2) -> Result<Option<SceneMesh>, String>`) — проекция через
  `transformed_vertices`/`project_particle_point`, all-or-nothing clip, screen
  area ≤1e-4 px² skip, `particle_render_color`, `uv=[0,0]`, плоские SceneVertex,
  сортировка projected-centre `ParticleSortItem`. `particle_quad_batches`
  активируется и при `has_mesh_particles()`: untextured trails/billboards
  собираются `None`-key runs (bit-identical geometry), затем финальный
  `UiImageBatch { texture: None, mesh }`. `update_ui_images` gate + `overlay_rects`
  без дублей trail. No-mesh системы по-прежнему идут legacy `ui_geometry` путём.
- Web: `particle_cpu::particle_mesh_geometry`; `overlay_batches` больше не
  ранний return для untextured: trails → billboards → mesh `ParticleBatch
  { texture: None }` последним для untextured/mesh-only/textured/mixed; no-mesh
  output unchanged. `game_ui::particle_overlay` уже загружает/добавляет batches
  по порядку. wasm check OK.
- Docs/schema summary: `ParticleMeshRenderer3D` теперь editor + native + web
  рисуют треугольники; UV валидируются, но не сэмплируются (`uv=[0,0]`, white
  fallback); `render_mode` ignored для mesh, `sort_mode`/`sorting_fudge`
  учитываются. Каталог 116 без изменений.
- Tests: native `particle_mesh::tests` 6 (projection/rotation/size/lifetime
  colour/clip/depth+index tie/sort_mode/mixed/no-mesh); native ui_cache 6
  (mesh-only untextured/textured, mesh+billboards/trails/textures, legacy
  overlay gating/no duplicate trails, bit-exact legacy); web particle_cpu 10+
  (projection/clip/color/sort, mesh-only/mixed, legacy bit equality, no-mesh old
  output; skip test now asserts mesh batch last); native 150, web 85 temp.
- Ограничения: flat unlit vertex colour; no normals/lighting; no mesh UV
  sampling; no polygon clipping; один mesh batch после всех trail/billboard
  (не interleaved); размер только live `particle.size`; overlay gated
  `ui.snapshot().is_some()`/no-rebind; no dedicated GPU/offscreen mesh test или
  wasm E2E (host CPU geometry + wiring tests; wasm compiles).

## UI: UiControl slider direction

- `UiControlDirection { left_to_right (default), right_to_left, bottom_to_top,
  top_to_bottom }` (`snake_case`); `UiControl.direction` serde default skip LTR;
  legacy JSON byte-identical; enum validation. Новый `ui_scene/control.rs`
  (UiControl/UiControlKind + direction + tests) и `ui_runtime/direction.rs`.
  Экспорт `voxy_gameplay::UiControlDirection`.
- Helpers: `UiControl::{with_direction, value_direction, slider_direction,
  slider_value_at}`, `UiControlDirection::{is_left_to_right, is_vertical,
  value_fraction_at, slider_key_delta}`. LTR geometry bit-identical. RTL:
  fill from right, knob centre x+w*(1-f); BTT/TTB: centred vertical track (20%
  width slider, 25% progress), fill from bottom/top, knob 45% cross-axis.
  Checkbox/radio/dropdown/tabbar ignore direction; scrollbars (UiScroll)
  unchanged; UiControlEvent unchanged.
- Pointer: `update_slider` использует `slider_value_at`: click/drag/release
  share mapping (LTR x, RTL 1-x, BTT 1-y, TTB y), clamp+step quantize. Keyboard:
  `SceneUiRuntime::{focused_control_direction, focused_slider_key_delta}`;
  spatial arrows LTR Right+/Left−, RTL Left+/Right−, BTT Up+/Down−, TTB
  Down+/Up−; cross-axis keys → None (previous focus movement); AccessKit
  Increment/Decrement остаются value-sign. Hosts use shared helper:
  voxy_player scene_input (native desktop/shared), editor keyboard/gamepad,
  app gamepad. Overlays: editor/native/web already use control_overlay_rects →
  direction automatic.
- Schema `game.ui-control.v1` summary documents direction, vertical layout,
  pointer/keyboard semantics, other kinds ignore; sample bottom_to_top slider
  (`"direction":"bottom_to_top"`); catalog 116 unchanged.
- 17 новых тестов: 7 control_tests (serde/legacy/validation, all-direction
  geometry round-trips, clamp/quantize, progress, non-slider no-op, key matrix),
  5 runtime pointer/keyboard tests, 5 host/schema tests (player keyboard, editor
  gamepad, native overlay, web keyboard, MCP schema). gameplay 1733, editor 836,
  native 140, player 8, web 76 temp; ui_scene split → 1303 prod (было 1488).
- Ограничения: vertical track layout — Voxy choice; legacy knob end-clamp
  сохранён (f=0/1 knob flush, centre exact only interior; endpoints use axis
  point); pointer hit region unchanged (right/bottom exclusive → max edge click
  at RTL/BTT cannot hit); slider_value_at returns authored value for non-slider/
  degenerate rect; app WindowedPlayer gamepad polling no direct unit test;
  no full-workspace gate in temp.

## Проверка

- Temp: gameplay 1733, editor 836, native 150/140, web 85/76, player 8.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7967 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
