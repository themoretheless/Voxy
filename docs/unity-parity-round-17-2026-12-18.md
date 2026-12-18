# Unity parity, раунд 17: ParticleRenderer3D render modes, pseudo-localization + named tables

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-16-2026-12-18.md](unity-parity-round-16-2026-12-18.md).
MCP-каталог 111 → **112** схем (`game.particle-renderer-3d.v1`).

## Частицы: ParticleRenderer3D render modes

- Новый компонент `ParticleRenderer3D` (`game.particle-renderer-3d.v1`) на
  same-owner `ParticleEmitter3D` (optional; absent = legacy Billboard):
  `render_mode: ParticleRenderMode3D { billboard (default), stretched_billboard,
  horizontal_billboard, vertical_billboard }`, `length_scale` 0.1..=20
  (default 2.0), `velocity_scale` 0..=10 (default1), `camera_scale` 0..=10
  (default1). Serde defaults skip; unknown reject; renderer on non-emitter
  отклоняется metadata/build/sync; inactive игнорируются; `MAX_PARTICLE_RENDERERS=64`.
  `ParticleSystem::{particle_renderer(index), particle_render_mode(index)}`.
- Shared geometry `particles_3d/render_geometry.rs`: `particle_render_quad` /
  `ParticleRenderQuad` / `MAX_STRETCHED_BILLBOARD_LENGTH=4096`.
  Billboard = bit-identical legacy arithmetic. StretchedBillboard — screen quad
  вдоль проекции screen-space velocity: длина = size × length_scale ×
  velocity_scale × world_speed (clamp 4096 px), ширина = size; zero/parallel
  velocity или scale 0 → обычный billboard. HorizontalBillboard — world XZ
  quad; VerticalBillboard — world Y × horizontal camera right quad (facing
  camera horizontally); углы проецируются, all-or-nothing cull при любом
  behind/out-NDC/degenerate; `camera_scale` масштабирует logical-pixel→world
  extent (0 → cull). Depth key = projected center ndc.z; UV/rotation для
  world modes игнорируется (rotation применяется к billboard/stretched);
  fade/interpolation/UV path без изменений.
- Hosts используют общую geometry: editor `app/particles.rs`
  (`build_mesh_for_system`, textured/untextured; legacy slice `build_mesh`
  unchanged); native `render.rs`/`ui_cache.rs` (`particle_billboard_for`,
  `particle_sprites_for_system`, textured batches); web `particle_cpu.rs`
  (`billboard_for`, `billboards_for_system`, textured batches) +
  `project_game.rs` registry `register_project_particles`.
- 14 новых gameplay render-тестов (всего 1386), editor lib 798, native 118,
  web 37; schema/sample/count 112; legacy bit-parity покрыт.
- Ограничения: world-aligned quads approximated by rect+rotation primitive
  (mean edge lengths/center; no partial corner clip); size stays logical px;
  V billboard edge-on culled top-down; `camera_scale` — наш множитель, не
  Unity camera-velocity; no GPU pixel diff/inspector UI.

## Локализация: pseudo-localization и named tables

- `LocalizationLocale` новые serde-default поля: `pseudo: bool` (default
  false, skip) и `table: Option<String>` (skip None). `LocalizationTable.name:
  Option<String>` (≤128 bytes, non-blank, no control, exact, skip None).
- Pseudo: `pseudo_localize_text` — оборачивает `[...]`, ASCII letters →
  accented/lookalike (a→á, b→ƀ, c→ç, …), non-ASCII/digits/punctuation/whitespace
  unchanged; сохраняет `{name}` placeholders, `{{`/`}}` escapes, `number`
  directives и argument values; `plural`/`select` choice bodies рекурсивно
  трансформируются; детерминизм; output ≤ MAX_LOCALIZATION_TEXT_BYTES=4096
  (UTF-8 boundary, closing `]` retained; oversized placeholder dropped whole).
  `LocalizationTable::format_localized_for` применяет pseudo до format;
  raw resolve возвращает authored template. UI text, tooltip/dropdown/input-
  hint extras, accessibility copies — pseudo; image/font/audio asset keys —
  НЕ pseudo.
- Named tables: multiple active `LocalizationTable` разрешены, если все
  именованы уникально; lone active table выбирается без `table` (legacy);
  >1 active требуют selector.table; selector.table должен указывать active
  table; duplicate active names reject; unnamed active в multi-table reject;
  inactive tables ignored (duplicate inactive names ok). `switch_scene_locale`
  сохраняет pseudo/table и не создаёт selector при ambiguous multi-table.
  `validate_localization_metadata`, `scene_locale_chain`, `match_scene_locale`,
  UI text/extras используют selected table. `LocalizationAssetTable` остаётся
  single/scene-wide и не выбирается `table`.
- 20 новых тестов: pseudo mapping/placeholders/directives/bounds, pseudo off
  exact, missing→default pseudo, fallback; named table validation/duplicates/
  selection/legacy; lookup/chain/match/UI text/extras/accessibility pseudo;
  asset-key exclusion. localization 61, gameplay 1381 (temp), editor UI
  literals updated `..Default::default()`.
- Ограничения: `table` выбирает только text tables; asset table shared; pseudo
  transforms templates pre-format (arguments untouched); switch refuses
  ambiguous multi-table; no host locale editor.

## Проверка

- Temp: gameplay 1386/1381, editor 798, native 118, web 37.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7497 passed, 0 failed,
  433 ignored**.
