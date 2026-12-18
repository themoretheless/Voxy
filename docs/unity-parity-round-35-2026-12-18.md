# Unity parity, раунд 35: word spacing и UiTextOverflow

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-34-2026-12-18.md](unity-parity-round-34-2026-12-18.md).
MCP-каталог 117 → **118** схем (`game.ui-text-overflow.v1`).

## UI: UiTextSpacing.word_spacing

- `UiTextSpacing` получил `word_spacing: f32` (default `0.0`, bounds
  `-10.0..=50.0`, serde `default`, `skip_serializing_if` для нуля). Нулевой
  `word_spacing` не попадает в JSON, поэтому существующие snapshot/checkpoint
  с `text_spacing` остаются byte-identical; невалидный (`NaN`, ±∞, вне bounds)
  отклоняется и в snapshot, и в checkpoint.
- `voxy_text::TextSpacing` получил `word_spacing`; `TextSpacing::NONE` = 0.
  Advance одного glyph: `max(0, advance + character_spacing + (word_gap ?
  word_spacing : 0))`; при `character_spacing == 0 && word_gap == false`
  возвращается точный legacy `f64` (0 bit-exact). Семантика gap: **после
  последнего символа каждого inter-word Unicode whitespace cluster** (maximal
  run Unicode whitespace, у которого есть non-whitespace до и после в той же
  shaped line). Один gap на run (`"one  two"` = один gap), leading/trailing
  whitespace и переводы строк gap не дают. NBSP/U+2003 и прочие Unicode
  whitespace считаются; multi-byte ок.
- Word gap учитывается в `prepare_font_runs` (advances, `TextRun::advance`,
  `ShapedSpan` → caret/click/selection), `measure_bidi` / `measure_fallback`
  (wrap measurement), paragraph/fallback paragraph (gap remap через
  `line_source_offsets`), `prepare_bidi`, `prepare_with_spacing`,
  `prepare_fallback_with_spacing`, `prepare_editable_with_spacing` (окно
  прокрутки, caret mapping) — все используют те же effective advances.
  Композиция с `character_spacing` аддитивная до zero-clamp; negative
  `word_spacing` поджимает, effective advance клампится в 0.
- Schema `game.ui-text-spacing.v1`: summary и sample обновлены
  (`word_spacing: 1.0` в sample рядом с `line_spacing: 1.25`,
  `character_spacing: 2.0`). `text_line_height`/`text_line_height_at` не
  зависит от word spacing.
- Экспорты: `MIN_UI_TEXT_WORD_SPACING`, `MAX_UI_TEXT_WORD_SPACING`.

## UI: UiTextOverflow (max_lines + ellipsis)

- Новый serde-компонент `UiTextOverflow` (`game.ui-text-overflow.v1`,
  deny_unknown_fields) на same-owner `UiElement` с UiText: `max_lines: u8`
  `1..=16` (default `1`), `ellipsis: bool` (default `true`); presence включает
  политику, отдельного флага нет. Textless элементы — validated no-op;
  невалидный `max_lines` (0, 17, 255) отклоняется и на inactive узлах;
  unknown fields reject. Snapshot `text_overflow: Option<UiTextOverflow>`;
  checkpoint `Layout.text_overflow` optional (`skip_serializing_if none`,
  legacy payload без ключа → None, byte-identical); resolved visible text /
  line count / truncation в checkpoint не пишутся и выводятся заново.
- Prepare (`prepare_ui_text*`, static labels; single-line fast path и
  paragraph path): если полный wrapped layout помещается в `max_lines` строк и
  в ширину clip — run bit-identical legacy, `truncated = false`. Иначе:
  - `ellipsis = false`: binary search по UTF-8 char boundaries на longest
    prefix, чей paragraph layout укладывается в `max_lines` строк; хвостовые
    строки и их glyphs отброшены; trailing whitespace префикса trim-ится.
  - `ellipsis = true`: binary search по char boundaries на longest prefix P,
    для которого `P + '…'` (U+2026) wraps в ≤ `max_lines` строк и его
    `advance()[0] <= clip width`; trailing whitespace перед `…` trim-ится.
    `…` глиф имеет cluster = длине P; пробелы/пунктуация сохраняются как в
    plain text. Если даже `…` один шире clip — он всё равно эмитится (best
    effort), если шрифт без U+2026 — fallback к line clipping без ellipsis.
    Одиночное неразрывное слово шире clip тоже ellipsize-ится (в отличие от
    legacy, где оно overflow-ит): predicate требует `advance <= width`.
  - Copy: full-width строки, обычный word wrap; single-line текст, который
    влезает, fast-path остаётся как был.
- `visible_text`: для legacy/не-truncated = `source.content`; для truncated —
  ровно prefix (+ `…`). `source.content`/`source.size` остаются authored.
  `PreparedUiText` получил `line_count: usize` (0 для пустого текста, иначе
  число видимых строк после cap; по glyph baseline geometry как decorations /
  best fit), `truncated: bool`, `visible_text: String`. `PreparedUiText`
  cache key включает overflow descriptor; cache хранит и метаданные.
- Caret/click/selection: `TextCaretLayout::from_prepared`, editor caret,
  web/native caret overlays используют `visible_text`; для single-line
  overflow-меток (например `max_lines = 1`) boundaries/`caret_byte` считаются
  только по видимому тексту, полный authored-text клик отклоняется по
  длине, клик за конец клампится к концу visible text. Wrapped multi-line
  метки по-прежнему не имеют `TextCaretLayout` (legacy ограничение
  single-line click-layout, не изменено).
- Best fit: `fits` использует `min(rendered_line_count, max_lines)` (то есть
  `max_lines * line_height_at(size) <= rect height`); candidates shape-ятся
  через тот же overflow pipeline; выбранный размер и `line_count`/`truncated`
  согласованы. Без overflow поведение и критерии прежние.
- Rich text: markup парсится до overflow (как и раньше), поэтому ellipsis
  режется по stripped plain text; spans не мутируются; decorations строятся
  по видимым glyphs (только visible rows), `rich_text_decorations` для
  overflow-метки покрывает ≤ `max_lines` строк. `…` cluster = длине префикса
  (byte в source text), поэтому style lookup по нему детерминирован.
- Editable `game.ui-text-input.v1` поля (focused, single-line horizontal
  scrolling window) overflow не применяют — политика max-lines/ellipsis
  относится к static labels и placeholder-подписям; descriptor при этом
  валидируется. `UiTextOverflow` не отвергается на text-input владельцах.
- Hosts используют prepared glyph run как раньше; `PreparedUiText.visible_text`
  доступен для caret/selection; `line_count`/`truncated` — для decorations/
  layout-потребителей.
- Checkpoint: descriptor only (`text_overflow: {max_lines, ellipsis}`);
  `visible_text`/`line_count`/`truncated` в JSON отсутствуют; invalid
  `max_lines`/unknown fields/неверные типы отклоняются при restore.
  Editor accepted-text archive: для truncated label в `Label` пишутся
  optional `line_count`, `truncated`, `visible_text` (legacy labels их не
  пишут — wire byte-identical); decode валидирует (missing/extra/out-of-range
  metadata → reject), legacy decode без полей пересчитывает `line_count` по
  glyph geometry (best effort, line_spacing в archive не хранится) и берёт
  `visible_text = source.content`.
- Exports: `UiTextOverflow`, `UI_TEXT_OVERFLOW_SCHEMA`, `UI_TEXT_ELLIPSIS`,
  `MIN/MAX/DEFAULT_UI_TEXT_OVERFLOW_MAX_LINES`,
  `UiElementSnapshot::text_overflow`, `PreparedUiText::{line_count,
  truncated, visible_text}`. Schema sample: `{"max_lines":2,"ellipsis":true}`;
  summary описывает max_lines/ellipsis/U+2026/best-fit/checkpoint.

## Тесты

- Новых тестов 21. `voxy_text` 6: gap clusters (Unicode whitespace, multi-space
  = 1 gap, leading/trailing, newline), zero word spacing bit-exact во всех
  prepare paths, advances по gap-ам, wrap + caret/click boundaries,
  композиция с character/line spacing + negative clamp, fallback/editable
  window/scroll. `voxy_gameplay` 13: UiTextOverflow serde/bounds/extraction/
  inactive/textless (4 в `text_overflow.rs`), `ui_text.rs` 8 (clip rows без
  ellipsis, exact-fit legacy bit-exact, ellipsis longest-prefix + UTF-8 +
  trailing whitespace + max_lines=16 + 1-line, caret/click/selection по
  visible_text, word_spacing gameplay advance/wrap/caret, best-fit cap,
  rich-text decorations, invalid snapshot), checkpoint 1 (+ word_spacing
  persistence/legacy/invalid в существующем тесте). Editor 2: schema
  summary/sample/roundtrip/invalid + archive truncated roundtrip/tamper.
  Schema catalog count 117 → 118 во всех счётчиках (mcp mod/schemas,
  `tools/test_voxy_mcp.py`, `docs/voxy-mcp.md`).
- Runs: `voxy_text` 36; `voxy_gameplay --lib` 1780; `voxy_editor --lib` 845
  passed / 62 ignored; `voxy_native_player` 153; `voxy_player` 31; `voxy_web`
  87. `cargo fmt --all -- --check`, clippy `-D warnings` по изменённым крейтам
  (`voxy_text`, `voxy_gameplay`, `voxy_editor`, `voxy_native_player`,
  `voxy_player`, `voxy_web`), depgraph source-budget
  (`crates/voxy_text/src/run.rs` разгружен: checkpoint-кодеки вынесены в
  `crates/voxy_text/src/run/checkpoint.rs`, production <1500) и
  `cargo check -p voxy_web --target wasm32-unknown-unknown --lib --tests` — OK.

## Проверка

- Temp worktree `/tmp/voxy-u35-text` (detached at `8ee5c899`), общий
  `CARGO_TARGET_DIR`. Новые файлы: `crates/voxy_gameplay/src/ui_scene/
  text_overflow.rs`, `crates/voxy_text/src/run/checkpoint.rs` (вынесенные
  checkpoint-кодеки), этот документ.
- `cargo test -p voxy_depgraph --test sources` — 5/5, production line budget
  OK после split.
- `cargo clippy -p voxy_text -p voxy_gameplay -p voxy_editor
  -p voxy_native_player -p voxy_web -p voxy_player --all-targets -- -D
  warnings` — OK; `cargo fmt --all -- --check` — OK.

- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8036 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.

## Ограничения

- Overflow не применяется к focused editable text-input (single-line
  scrolling window); placeholder-подписи (display-only) применяют.
- Wrapped multi-line labels не получают `TextCaretLayout` — это прежнее
  ограничение single-line click-layout; visible_text ограничивает mapping.
- Если шрифт не содержит U+2026, ellipsis деградирует к простому line
  clipping (документировано).
- Archive без overflow metadata (старый/битый payload) не может восстановить
  truncation: `truncated=false`, `visible_text` = source.content (best effort).
