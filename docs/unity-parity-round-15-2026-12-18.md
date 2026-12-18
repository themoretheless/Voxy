# Unity parity, раунд 15: UI text shadow/outline, localization fallback/startup matching

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-14-2026-12-18.md](unity-parity-round-14-2026-12-18.md).
MCP-каталог 109 → **111** схем (2 UI text effect).

## UI: UiTextShadow и UiTextOutline

- `UiTextShadow` (`game.ui-text-shadow.v1`) на same-owner `UiElement`:
  `offset: [f32;2]` -1024..1024 (default [1,1]), `color: [f32;4]` 0..1
  (default [0,0,0,0.5]); `UiTextOutline` (`game.ui-text-outline.v1`):
  `color` 0..1 (default opaque black), `distance` 0.5..16 (default 1.0).
  serde deny_unknown_fields, defaults; same-owner UiElement required, textless
  element — валидный no-op; inactive/disabled валидируются.
- Snapshot `UiElementSnapshot` получил optional `text_shadow`/`text_outline`
  (None absent), effective CanvasGroup alpha умножает alpha декораций;
  authored descriptors не меняются. Общий источник проходов:
  `UiElementSnapshot::text_effect_passes()` — одинаковый PreparedUiText run/
  font/size/localized text/alignment origin, offset в logical pixels, тот же
  text_clip(). Порядок: **shadow → outline L/R/U/D (4-neighbour, ±distance) →
  main text**. Цвета декораций независимы от UiElement.color/UiText.color/
  UiButtonTransition.
- Checkpoint: optional `text_shadow`/`text_outline` (skip None, default),
  legacy JSON байт-идентичен; invalid effect values reject.
- Hosts: editor `ui_draw.rs` — один mesh на pass (bg/image, shadow, outline×4,
  main; glyph budget 8192×6); native `render.rs` `build_ui_text_draws` —
  `upload_ui_label` на pass (tooltip/notice/caret пути не затронуты);
  web `game_ui.rs` — проходы в том же порядке, clip, atlas budget 32MiB
  учитывает каждый pass. Legacy draw output exact.
- 2 новых schema entry (каталог 111), регистрация, samples; 226 ui_тестов
  (+8), editor ui_ 101, native ui 14/text 15, web 24, wasm check.
- Ограничения: outline 4-neighbour (без 8-neighbour option); outline не
  расширяет clip; дополнительные draw calls/atlas; нет GPU pixel-diff; нет
  inspector UI.

## Локализация: fallback chain и startup matching

- `LocalizationLocale.fallback_locales: Vec<String>` (serde default skip
  empty; ≤8, BCP47-like, unique case-insensitive, != selected); legacy JSON
  идентичен. Цепочка: selected → fallback_locales по порядку → legacy
  table `fallback_locale` → `default_locale`, dedupe case-insensitive, cap
  `MAX_LOCALIZATION_LOCALE_CHAIN=11` (fallback max 8). Undeclared fallback
  tags допускаются (пропускаются lookup). `set_locale` удаляет новый selected
  из fallbacks.
- `locale_chain_for`, `resolve_for`, `resolve_in_locale_for`,
  `format_localized_for`, `scene_locale_chain(scene)`.
- `match_scene_locale(scene, requested_tag) -> Result<Option<String>>`:
  case-insensitive exact → progressively shorter BCP47 prefix (`zh-Hans-CN` →
  `zh-Hans` → `zh`) по union declared locales text+asset table; внутри
  кандидата precedence selector locale → fallback_locales → text table
  fallback/default → asset table fallback/default → оставшиеся locales
  text-then-asset; exact match anywhere beats shorter prefix; результат —
  declared spelling. Garbage/oversized → Ok(None); metadata validation errors
  propagated.
- `switch_scene_locale_for_tag(scene, tag)` — match + normalized switch;
  no match не меняет сцену. Все UI/audio/font/tooltip/dropdown/input-hint
  резолверы и prefix preload используют полный selector fallback chain.
- 9 новых тестов: цепочка selected/fallbacks/legacy/default, validation/serde/
  caps, exact→prefix matching case-insensitive, union/chain precedence,
  switch/noop, fallback locales для text/image/font/audio/font preload,
  set_locale dedupe. localization 51, ui_scene 94, audio_scene 56,
  scene_resources 4, gameplay 1328.
- Ограничения: matching возвращает только declared locales; exact в любой
  declared locale важнее prefix из текущей цепочки; scene_locale_chain
  предпочитает text table; switch не переносит previous selected в fallbacks;
  нет persisted user preference/system locale cache или host wiring
  (hosts dirty); host selector hunks (web navigator.language, native LANG)
  приведены в отчёте агента.

## Проверка

- gameplay 1328 (в temp), ui_ 226, editor ui_ 101, native 14, web 24.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7417 passed, 0 failed,
  433 ignored**.
