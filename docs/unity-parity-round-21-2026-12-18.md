# Unity parity, раунд 21: UI AspectRatioFitter/Video aspect ratio, localization date/currency и события смены locale

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-20-2026-12-18.md](unity-parity-round-20-2026-12-18.md).
MCP-каталог остаётся **113** (новых authored-схем нет).

## UI: aspect fit modes и VideoPlayer aspectRatio

- `UiImageAspectFit { fit_inside, fit_outside, fit_horizontally, fit_vertically,
  stretch }`; `UiImage.aspect_fit: Option<UiImageAspectFit>` и
  `UiImage.aspect_ratio: Option<f32>` (1/16384..=16384 fallback когда
  source_size отсутствует). `UiImage::resolved_aspect_fit()`: explicit
  aspect_fit wins; legacy `preserve_aspect: true` + None → FitInside;
  preserve_aspect geometry bit-identical. Aspect source precedence: source_size
  → aspect_ratio → UV-span aspect.
- FitInside = legacy letterbox; FitOutside = cover + crop to `clip ∩ rect`
  (пропорциональные UVs, не выходит за target); FitHorizontally/FitVertically
  matching one axis, centered, bounded caller clip; Stretch fill. Compose перед
  Simple/Sliced/Tiled/Filled geometry как legacy preserve_aspect. Limits safe.
- `VideoPlayerElement` новые serde-default поля: `aspect_ratio:
  VideoAspectRatio { no_scaling(default), fit_inside, fit_outside,
  fit_horizontally, fit_vertically, stretch }`, `source_size: Option<[f32;2]>`
  1..=16384. Runtime sync/step/restore пишет aspect metadata в same-owner
  UiImage (`aspect_fit`, `source_size`); per-entry `VideoAspectState` держит
  authored поля и восстанавливает их при возврате к no_scaling; no_scaling с
  самого начала не трогает scene/change_token (legacy bit-identical);
  checkpoint wire shape не изменён (restore переприменяет aspect+frame).
- Hosts уже идут через `image.patches`: добавлены mesh tests editor ui_draw,
  native ui_images, wasm web game_ui (FitInside letterbox + FitOutside UV
  crop); checkpoint literals/sprite preservation обновлены. Schema summaries/
  samples `game.ui-image.v1`/`game.video-player.v1`; count 113.
- 12 новых тестов (6 image + 6 video): geometry modes, legacy exact, clip/
  bounds, video writes/no_scaling/restore/checkpoint/snapshot. gameplay 1482,
  editor 809, native 131, web 45.
- Ограничения: нет отдельного UiAspectRatioFitter компонента (поля on UiImage);
  FitOutside всегда target-clipped; H/V могут выходить за target и зависят от
  caller clip; source_size min 1.0; aspect_ratio fallback; video fit mutates
  UiImage в scene (как texture-write); no browser GPU E2E.

## Локализация: date/time/currency formatting + locale change events

- Date/time directives: `{when:date|time|datetime[,pattern|short|medium|long]}`.
  Defaults `yyyy-MM-dd`, `HH:mm:ss`, `yyyy-MM-dd HH:mm:ss`. ISO date/datetime
  `YYYY-MM-DD[T ]HH:MM:SS[.fraction][Z|±HH:MM|±HHMM]` (lowercase t/z),
  integers: Unix seconds или ms (fallback, `ms` suffix forces ms). No offset =
  UTC; offsets convert to UTC. Proleptic Gregorian years 1..=9999, validation,
  fractional truncated to ms. Tokens yyyy, MM/M, dd/d, HH/H, mm/m, ss/s, SSS,
  'quoted' literals ('' apostrophe), non-ASCII literal; unknown/longer runs
  invalid; pattern ≤64 bytes. Presets numeric only по locale (en-US M/d/yyyy,
  de/ru d.M.yyyy, ja yyyy/M/d, en-CA/unknown ISO; long ISO); time short/medium/
  long; datetime joins space; UTC 24h.
- Currency: `{amount:currency[,CODE]}`; 3-letter code uppercase; USD/EUR/RUB/
  GBP → $ € ₽ £ prefix; other → `CODE ` prefix; no code → locale default
  (`default_currency_code(locale)`: region→language→USD; en-US USD, en-GB GBP,
  de-DE EUR, ru-RU RUB, de-CH CHF, ja-JP JPY, unknown USD). 2 decimals, comma
  grouping, `.` decimal, sign before symbol/code, rounded zero unsigned,
  |amount|≤1e15, f64 rounding; locale separators/placement unchanged.
  Invalid/missing/out-of-range → whole placeholder literal.
- Pseudo сохраняет date/time/currency directives verbatim; end-to-end snapshot
  test pseudo+date+currency+locale default.
- `LocalizationChange { previous: Option<String>, current: String, chain:
  Vec<String> }` (runtime-only, not serde/schema/checkpoint); API
  `switch_scene_locale_event`, `switch_scene_locale_for_tag_event`,
  `switch_loaded_scene_locale_for_tag_event`. previous = prior selector locale
  or None (table default active); current = after; chain = scene_locale_chain
  owned; Ok(None) = no-op unchanged (no spelling rewrite), first selector
  всегда Some; invalid/conflict → Err; loaded variant даёт runtime-locale-NNNNNN
  identity.
- Exports: `LocalizationChange`, `default_currency_code`,
  `MAX_LOCALIZATION_DATE_PATTERN_BYTES`, switch event functions. 15 новых
  тестов; localization 78, ui_scene 126, gameplay 1485.
- Ограничения: presets numeric only (no month/weekday names; long ISO); UTC
  only/no DST; no leap seconds; f64 rounding/1e15 cap; no locale-dependent
  separators/symbol placement; bounded currency map; no persisted event log.

## Проверка

- Temp: gameplay 1482/1485, editor 809, native 131, web 45.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7635 passed, 0 failed,
  433 ignored**. Locale change APIs вынесены в `localization/events.rs` под
  line budget.
