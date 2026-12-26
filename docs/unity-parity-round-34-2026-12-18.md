# Unity parity, раунд 34: UiTextBestFit, VideoPlayer render/time-reference metadata

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-33-2026-12-18.md](unity-parity-round-33-2026-12-18.md).
MCP-каталог 116 → **117** схем (`game.ui-text-best-fit.v1`).

## UI: UiTextBestFit (resizeTextForBestFit)

- Новый serde-компонент `UiTextBestFit` (`game.ui-text-best-fit.v1`,
  deny_unknown_fields) на same-owner `UiElement` с UiText: `min_size: f32`,
  `max_size: f32`, defaults 8.0/32.0, bounds 1..=128, min<=max; presence =
  enabled; textless valid no-op; same-owner required; inactive validated;
  отсутствие компонента — legacy `UiText.size` bit-exact.
- Каскад кандидатов детерминированный descending: `max_size`, все целые строго
  между, затем `min_size` (float endpoints всегда; без дублей; ≤128). Fit:
  `advance()[0] <= element.rect[2]` и `line_count * text_line_height_at(size)
  <= element.rect[3]` (line_count по glyph baselines, text_line_height_at
  включает line_spacing). Exact f32 `<=`, largest wins; none → min_size
  (overflow). Same shaping path (wrap/char spacing/rich text/fallback/caret);
  rejected candidates не попадают в cache/atlas budget; chosen run shared.
- Chosen size: `PreparedUiText.font_size: f32` (legacy = source.size bit-exact);
  `source` остаётся authored. Rich-text decorations используют `label.font_size`
  + `text_line_height_at(label.font_size)`; text-effect offsets размер-
  независимы. Snapshot `text_best_fit: Option<UiTextBestFit>`; checkpoint
  `Layout.text_best_fit` optional (legacy key-less → None; invalid rejected);
  resolved size re-derived. Editor accepted-text archive `Label.font_size:
  Option<u32>` bits пишется только при font_size != source.size (legacy wire
  byte-identical), decode default=source.size, bounds validated/tamper rejects.
- Hosts: share prepared run; editor ui_draw test (best-fit draw == authored-at-
  chosen geometry/atlas/decorations); native layouts/glyphs/decorations ==
  authored-at-chosen; web caret layout height/boundaries chosen run; caret
  overlays use label.font_size; click/selection from prepared TextCaretLayout;
  runtime click+Shift-selection test uses chosen size.
- Exports: `UiTextBestFit`, `UI_TEXT_BEST_FIT_SCHEMA`, MIN/MAX/DEFAULT min/max
  constants; `UiElementSnapshot::text_best_fit`; schema sample `{"min_size":
  8.0,"max_size":32.0}`; catalog 117 (mcp/schemas.rs/mod.rs/docs/voxy-mcp/tools).
- 21 новых тестов (16 gameplay: max fit/run equality, exact width+height
  boundaries, wrap height, min fallback, min==max, fractional bounds, spacing
  interaction, caret/click/selection, invalid snapshot, full 1..128 fallback,
  cache sharing, decorations, runtime selection, checkpoint; 3 editor; 1 web;
  1 native). gameplay 1763, editor 842, web 87, native 153, player 8 temp.
- Ограничения: `game.ui-text-scale.v1` масштабирует только authored UiText.size;
  bounds — authored logical px; runtime logical caret fallback (без prepared
  metrics) uses authored size (all hosts publish prepared); multiline только
  через wrap (`\n` по-прежнему rejected UiElement::valid); line count по glyph
  baselines.

## VideoPlayer: render / time-reference / wait / skip metadata

- Новые enums: `VideoRenderMode { api_only (default), render_texture,
  material_override, camera_far_plane, camera_near_plane }`,
  `VideoTimeReference { freerun (default), internal_time, external_time }`.
- `VideoPlayerElement`: `render_mode`, `time_reference`, `wait_for_first_frame:
  bool` (default false), `skip_on_drop: bool` (default true), serde default
  skip default → legacy JSON byte-identical; explicit defaults re-serialize
  identically; unknown/camelCase/wrong types reject. New `VideoPlayerState`
  fields + getters `SceneVideoRuntime::{render_mode, time_reference,
  wait_for_first_frame, skip_on_drop}(owner) -> Option<...>`.
- Metadata-only: frames всегда идут в same-owner UiImage (host render targets/
  camera planes не подключены); fixed-step clock — единственный time source
  (external clock не подаётся); frame 0 сразу writing (wait не блокирует);
  multi-frame step всегда прыгает к target frame (skip_on_drop=false принят,
  но не honoured); синхронизация/правки метаданных не двигают clock/события;
  never checkpointed (derive from current descriptor every sync/step/restore).
- `VideoAspectRatio` и `VideoTimeUpdateMode` moved в `ui_runtime/video/
  metadata.rs` (видео-модуль 253 строки) для budget; video.rs 1487 prod.
  Schema summary обновлён; sample остаётся legacy (defaults), catalog 116
  (video feature новых схем не добавляет; best-fit выше даёт 117).
- 4 новых gameplay теста: enum serde/unknown rejection, descriptor legacy/
  roundtrip/validation, state getters/sync/metadata-only clock, metadata not
  checkpointed/restore derives; editor+editor checkpoint+native checkpoint
  tests; gameplay 1751 temp.
- Ограничения: `allow_frame_dropping` не добавлялся (не Unity member);
  render_mode/time_reference/wait/skip ничего не меняют; wasm full-deps clippy
  падает на pre-existing voxy_storage drop_non_drop (unrelated).

## Проверка

- Temp: gameplay 1763/1751, editor 842, native 153, web 87, player 8.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8015 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
