# Unity parity, раунд 26: UiTextInput content types/маскирование, CLDR plural expansion + ordinal

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-25-2026-12-18.md](unity-parity-round-25-2026-12-18.md).
MCP-каталог остаётся **114** (новых authored-схем нет).

## UI: UiTextInput content_type / character validation / password mask

- `UiTextInput.content_type: UiTextInputContentType` serde snake_case default
  `standard` (skip default): `standard`, `password`, `integer_number`,
  `decimal_number`, `alphanumeric`, `name`, `email_address`; unknown enum
  rejects; legacy JSON exact. `UI_TEXT_INPUT_PASSWORD_MASK = '*'`.
  helpers `UiTextInputContentType::{is_standard, display_text, filter_insert}`,
  `UiTextInput::{filter_insert, masks_text}`.
- Filtering (`filter_insert(current, range, value)`): candidate-shape проверяется
  в выбранном range; existing chars никогда не переписываются.
  integer: ASCII digits + optional single leading '-'; decimal: same + at most
  one separator (',' нормализуется в '.'; `.5`, `-.5`, `5.` allowed); alphanumeric:
  Unicode alnum; name: Unicode letters/digits + space `- _ . '`; email: ASCII
  letters/digits + `. _ % + - @`, at most one '@' (no full validation);
  standard/password любой non-control. Filtered subset вставляется (paste/
  replace/IME/typing); rejected-only → No change/Ok(None), без event, selection
  сохраняется; empty value всё ещё удаляет selection/clear; undo/redo unaffected.
  `max_bytes` применяется к filtered raw value (subset может влезть, даже если
  raw input больше; over-budget error без mutation).
- Password: display даёт один `*` на raw Unicode scalar (placeholder literal
  unmasked). `snapshot_with_text`/`text_overlay_snapshot` mask content, runtime
  `text_input.text` raw; `text_overlay_snapshot` сравнивает masked display
  (фикс утечки raw в editor). `text_input_display` теперь `Option<String>`
  (masked или placeholder); новый `text_input_display_value` (без placeholder).
  Raw text остаётся в text_value/events/copy/cut, cursor/selection bytes,
  checkpoints.
- Caret/accessibility mapping: `text_input_display_cursor`, `_display_selection`,
  `focused_text_display_cursor`, `text_input_raw_cursor`; display consumers
  (native runtime/ui_cache/text_overlay, editor game_ui/game_ui_input/ui_probe,
  web game_ui, player accessibility) переведены; `clicked_text_caret` maps
  display→raw. AccessKit value/accessibility text_content masked; desktop
  accessibility publishes masked value + display cursor/selection and maps
  SetTextSelection back to raw. Raw cursor/selection getters остаются raw.
- Editor `ensure_text_insertable` фильтрует до budget check; runtime_frame несёт
  raw runtime text + masked display; text_caret_state использует display offsets.
  Schema summary/sample: content_type `integer_number`, placeholder "Enter amount".
  Checkpoint descriptor roundtrips content_type; legacy default standard.
- 24 новых теста (9 filter/serde, 12 runtime, 2 editor, 1 accessibility, schema):
  all content types/edit paths, numeric edges, email @, rejected selection,
  undo/redo, raw-byte budget, password display/overlay/placeholder/copy/events,
  non-ASCII caret/selection/click, accessibility mask, read-only composition,
  refresh non-retroactivity, checkpoint roundtrip/legacy, editor IME/Ctrl+V.
  gameplay 1623, editor 817, native 134, player 30, web 49.
- Ограничения: no configurable password char; email — allowlist + single @ (не
  full grammar); alphanumeric/name Unicode, numeric/email ASCII; mask по scalar
  не grapheme; existing malformed numeric authored text не нормализуется;
  control chars error path до filtering; decimal ',' нормализуется только для
  новых chars; `text_input_display` API change Option<String>; desktop
  accessibility pre-dispatch input_limit ещё проверяет raw length до filtering.

## Локализация: CLDR cardinal expansion и ordinal directive

- Новый `localization/plural.rs` (531 prod): `PluralCategory` + CLDR 48.1
  cardinal/ordinal tables, operands (n/i/v/t/f), authordigit parsing.
  Cardinal расширены: fr, es, it, pt (+pt-PT override), nl, sv, da, no/nb/nn,
  fi, et, hu, tr, el, he, hi, id/ms, ja, zh, ko, vi, th, fa, ro, bg, hr/sr/bs,
  lt, lv, sl, cy. Existing en/ru/uk/be/pl/cs/sk/ar unchanged. `pt` one i0..1,
  `pt-PT` one i=1&v=0; fr/es/it/pt many для v=0 non-zero multiples of 1e6; id/ms/
  ja/zh/ko/vi/th other-only; cy zero/two/few/many. Unknown fallback i=1,v=0.
- Ordinal directive `{n:ordinal,...}` (alias `selectordinal`) — CLDR ordinal
  rules en, fr, it, sv, hu, hi, ms, vi, ro, uk, be, cy; остальные (incl ru/es/
  bg) → other. en 1/2/3 one/two/few, 11–13 other; negative uses abs; 1.0→one
  (f64 helper) vs authored "1.0"→other (v/t/f operands); missing/unknown category
  → other → literal. Same choice parsing/nesting/escapes/depth as plural.
  `ordinal_plural_category(locale, value)` exported; pseudo preserves keyword и
  рекурсивно трансформирует choice bodies.
- Tests: 14 новых (6 plural.rs + 7 localization + 1 pseudo): all cardinal
  families, decimals/operands, unknown/nonfinite, existing rules preserved,
  ordinal alias/rules/negative/decimal/malformed, nested select/plural/ordinal,
  escapes/depth, locale-supplying-translation. localization 93, ui_scene 148,
  gameplay 1616 temp.
- Ограничения: compact-decimal e/c operands не моделируются; many для fr/es/
  it/pt только plain v=0 integer multiples1e6; ordinal rules n-based only;
  `ar` decimal classification legacy (integers CLDR); CLDR 48.1 (49 draft
  changes напр. vi one не применены); two CLDR dispatchers получили allow.

## Проверка

- Temp: gameplay 1623/1616, localization 93, editor 817, native 134,
  player 30, web 49.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7796 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
