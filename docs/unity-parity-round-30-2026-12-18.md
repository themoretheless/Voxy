# Unity parity, раунд 30: web UI keyboard dispatch, caret/selection и control indicators

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-29-2026-12-18.md](unity-parity-round-29-2026-12-18.md).
MCP-каталог остаётся **115** (новых authored-схем нет).

## Web UI: keyboard input

- Новые wasm exports `WebEngine`: `project_game_ui_key(code, key, modifiers,
  repeat, pressed) -> bool` (modifier bits Ctrl=1, Shift=2, Alt=4, Meta=8;
  consumed или false если игры нет), `project_game_ui_copy() -> Option<String>`,
  `project_game_ui_cut() -> Result<Option<String>>`,
  `project_game_ui_paste(text) -> bool`, `project_game_ui_ime(text) -> bool`,
  `project_game_ui_status() -> String` (read-only JSON diagnostics для E2E).
  Legacy `project_game_key`/`project_key_with_shift`/pointer exports не
  изменились.
- `web/game.html`: canvas keydown/keyup сначала идут в `project_game_ui_key`;
  preventDefault + gameplay-fallback только если UI НЕ consumed. Skip при
  unloaded/recovering/IME composing (composing/isComposing/keyCode229). Alt
  всегда браузеру; прочие Ctrl/Cmd chords браузеру. Escape без UI state
  сохраняет `#package.focus()` fallback.
- Text focus: typing, Backspace/Delete, Left/Right/Home/End (+Shift selection),
  word moves, Ctrl/Cmd A/Z/Shift+Z/Y/Arrow/Backspace/Delete; Enter/Escape blur;
  ArrowUp/Down consumed no-op; content types/byte budget/read_only идут через
  `insert_text`/`paste_text`; display cursor/selection учитывают masked поля.
- Non-text: Tab/Shift+Tab + `focus_text_from_focus`; spatial arrows только в
  keyboard navigation; slider `adjust_focused_control`; Enter/Space combined
  activation bits через `key_press`/`key_release`; PageUp/PageDown
  `scroll_focused_page`; focus changes → `ensure_focus_visible`. Escape: text
  blur → close open UiDropdown → `ui.cancel()` → page fallback.
- Clipboard: Ctrl/Cmd+C/X/V не consumed → browser `copy`/`cut`/`paste` events
  обмениваются `clipboardData` с `copy_text`/`cut_text`/`paste_text`
  (+ navigator.clipboard fallbacks); `compositionend` → `project_game_ui_ime`.
  AltGr/Option text и Alt chords не вставляются; plain CDP rawKeyDown не
  запускает editing commands — E2E использует `commands:['copy'|'cut'|'paste']`.
- New modules: `project_game/keyboard_input.rs` (host-testable DOM router + 19
  tests), `keyboard_host.rs`, `game_ui/keyboard.rs`, `ui_status.rs`; dev-deps
  voxy_player/voxy_text (Cargo.lock +1) для host-тестов.

## Web UI: control indicators / caret / selection / focus ring

- Overlays в native порядке: per-element panel → `control_overlay_rects`
  (checkbox/radio/slider/progress/dropdown/tab-bar, indicator_clip, enabled) →
  existing focus ring → caret + selection → scrollbars → particles → images →
  labels → tooltip. `CaretLayout` портирован из native (`project_game/
  text_overlay.rs`): prepared glyph run, bidi caret_positions, glyph/advance
  fallback, clip clamp; caret затем selection; display selection в cache key;
  один `prepare_ui_text_at_cursor` run для caret metrics и label upload
  (touch hints included). RTL caret и masked/content-type поля покрыты.
- `project_game.rs` 1486/1500 prod; Cargo.toml dev-deps; web lib 74 (+25:
  19 keyboard_input + 6 text_overlay), wasm `--all-targets`, clippy, fmt,
  depgraph, engine boundaries OK. Release wasm пересобран.
- Chrome CDP E2E 4/4 (webgl/webgpu × DPR1/2), 98 проверок каждый, 0 page
  errors: Tab focus ring [255,237,108], Space checkbox indicator, Enter radio,
  slider ArrowRight 5→6, dropdown Enter cycle, caret diff 40px, Shift+Arrow
  selection 281px, typing/backspace/arrows/Home/End/Ctrl+A, real Chromium
  copy/cut/paste (`Pilota`), undo/redo, Ctrl+Backspace, chords not prevented,
  KeyW gameplay reachable without text focus и blocked при text focus,
  Enter/Space activation on release, dropdown Escape, pointer caret, IME,
  Escape fallback, Tab wrap. Round24/26/16 regressions PASS (scroll-tooltip,
  hover, touch, locale).
- Ограничения: clipboard только через browser copy/cut/paste events; AltGr/
  Option не вставляется; single-line Enter blurs (нет multiline submit);
  ArrowUp/Down в text field consumed no-op; named keys вне mapping — page/
  legacy; no web gamepad UI navigation; IME keyCode229 skipped; ui_status —
  diagnostics; E2E scripts в /tmp (не committed).

## Проверка

- Temp: web 74, wasm all-targets, clippy, fmt, depgraph, boundaries.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7898 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
