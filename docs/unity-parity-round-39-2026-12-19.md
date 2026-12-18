# Unity parity, раунд 39: rich-text `<size>`, UiTextInput character_limit

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-38-2026-12-18.md](unity-parity-round-38-2026-12-18.md).
MCP-каталог остаётся **119** (новых authored-схем нет).

## UI: rich-text `<size=N>`

- `UiRichTextSpan.font_size: Option<f32>` (serde default skip None): absolute
  logical px 1.0..=128.0; `<size=N>...</size>` (ASCII case-insensitive,
  whitespace around `=`/before `>`); inner size wins, outer resumes; crossing
  closes pop только свой kind; unclosed extends to end; `<<` escape; malformed/
  out-of-range/percent/exponent (`<size=0>`, `<size=129>`, `<size=150%>`,
  `<size=24px>`, `<size=1e2>`) остаются literal; valid()/coalescing учитывают
  font_size; size-only span valid; `main_text_glyph_size(cluster) -> Option<f32>`;
  pseudo/accessibility/snapshot/editor checkpoint roundtrip (legacy JSON exact,
  invalid sizes reject on restore).
- `voxy_text`: new `prepare_sized_fallback_with_spacing`,
  `prepare_sized_paragraph_with_spacing`, `prepare_sized_paragraph_fallback_
  with_spacing`; `TextLineMetric`/checkpoint, `TextRun::lines()`, `PlacedGlyph.
  line`. Один TextRun на label (owner-map снапшота не меняется): block top =
  baseline[1]−options.size; per-line size = max glyph size; height =
  paragraph_line_height(size)×line_spacing; shared baseline = line_top+size;
  mixed wrap at clip width; bidi visual runs split by size; per-glyph fallback
  на single-line fast path; character/word spacing, alignment/valign, overflow+
  ellipsis (ellipsis берёт size своего cluster/span, иначе base), fallback
  fonts. Best fit candidates scale only base UiText.size, `<size>` absolute;
  block height sums per-line heights (uniform path bit-exact). Decorations:
  mixed branch uses `glyph.line` + per-line baselines/per-glyph sizes для
  underline y/thickness, strike thickness; legacy equal-size path byte-for-byte.
- Hosts: editor ui_draw mixed-size shadow/outline/main passes, bold-copy offset,
  italic shear, per-glyph underline quads; native render.rs и web game_ui
  эквивалентные mixed-size tests; draw-loop не изменён (glyph quad уже несёт
  size/origin); prepare cache key включает per-byte size bits; editor archive
  wire optional `glyphs[].line`, `runs[].lines` (legacy wire exact; tamper
  rejects); schema summary `<size>`; catalog 119.
- Tests: voxy_text 46, gameplay 1814, editor 859 (62 ignored), native 159
  (8 ignored), mcp schemas 23, wasm check OK.
- Ограничения: no percent/relative sizes; wrapped mixed-size paragraphs
  используют block-face bidi (per-glyph fallback только single-line/new sized
  fallback API, не wired); rich labels не editable (handcrafted mixed-size
  snapshot с caret errors); line/baseline model Voxy top-anchored; no GPU
  pixel readback.

## UI: UiTextInput.character_limit

- `UiTextInput.character_limit: Option<u32>` serde default skip None; None =
  legacy unlimited; valid 1..=4096 (`MAX_UI_TEXT_INPUT_CHARACTER_LIMIT`);
  Some(0) invalid. Authored text chars().count() ≤ limit validated (placeholder
  не считается). Exports/methods: `UiTextInputContentType::accept_insert`,
  `UiTextInput::accept_insert`, `UiTextInput::within_character_limit`.
- Semantics: content-type filter runs first, then accepted inserted scalars are
  truncated to `limit − scalars kept in prefix/suffix` around replaced range;
  `filter_insert` остаётся content-only. Применяется в replace_text,
  replace_selected_text, insert_text (typing/IME), paste_text; max_bytes остаётся
  отдельным hard reject (no partial write); empty accepted result for non-empty
  value → silent Ok(None)/selection kept/no event; empty value clears selection.
  Undo/redo snapshots > limit prune; voxy_ui::TextInput получил private
  character_limit/set_character_limit; text_state limit применяет; descriptor
  shrink ниже runtime text → fallback authored text (как max_bytes).
  Checkpoint sets limit before set_text; tampered over-limit rejects.
- Hosts: editor `ensure_text_insertable` считает accept_insert до max_bytes
  budget; web `keyboard_input::{route_paste,route_ime_commit}` и wasm keyboard
  path; native keyboard mapping; desktop accessibility precheck now stores
  max_bytes/character_limit/content_type, accept_insert exact, queue trimming
  по accepted text; rejected-only still runtime no-op. Schema sample
  `"character_limit": 8` alongside integer_number; summary; catalog 119.
- 20 новых тестов: gameplay 12 (text_input 3, runtime 9), voxy_ui 1, editor 2,
  player accessibility 2, web 2, native app 1. Full workspace 8098 temp
  (baseline 8078 +20).
- Ограничения: Some(0) invalid (None — единственный unlimited); authored/
  restored text > limit invalid; descriptor shrink сбрасывает runtime text к
  authored (parallel max_bytes) и drops over-limit undo; placeholder не
  ограничивается; control chars error до filtering; password accessibility
  ReplaceSelectedText precheck bounds accepted inserted bytes only; runtime
  enforces final raw byte budget.

## Проверка

- Temp: size — gameplay 1814, editor859, native159, voxy_text46; charlimit —
  full workspace 8098, gameplay1813, editor859, voxy_ui22, web92, player33.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8124 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
