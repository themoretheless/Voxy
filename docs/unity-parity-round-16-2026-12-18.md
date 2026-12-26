# Unity parity, раунд 16: UI input placeholder/read-only, AudioSource playOnAwake/Play, web hover и startup locale

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-15-2026-12-18.md](unity-parity-round-15-2026-12-18.md).
MCP-каталог остаётся **111** (новых authored-схем нет).

## UI: UiTextInput placeholder / read_only / placeholder_color

- `UiTextInput` новые serde-default поля: `placeholder: Option<String>`
  (≤ max_bytes, без control chars), `read_only: bool` (default false),
  `placeholder_color: [f32;4]` 0..=1 (default `[0.6,0.6,0.6,0.8]`; экспорт
  `DEFAULT_UI_TEXT_INPUT_PLACEHOLDER_COLOR`). Legacy JSON без новых полей
  байт-идентичен; placeholder bytes входят в 64 KiB UI text/checkpoint budget.
- Snapshot: `text_input_placeholder_active` (extraction всегда false);
  `snapshot_with_text()`/`text_overlay_snapshot()` подставляют placeholder
  content + placeholder_color только для display и ставят флаг; authored
  descriptor не меняется. `snapshot_with_text` хранит runtime value в
  `text_input.text`.
- Runtime: `text_input_placeholder_active(owner)`,
  `text_input_display(owner)`, `text_input_read_only(owner)`. Placeholder
  показывается только когда runtime text пуст и поле **не в фокусе**
  (Unity-style; на focus скрывается, на blur возвращается). Non-empty text
  всегда важнее. Read-only делает все edit-мутации silent no-op (insert/
  replace/paste/cut/undo/redo/backspace/delete/word), focus/caret/selection/
  copy работают; editor `ensure_text_insertable` short-circuit.
- `ui_text.rs`: placeholder-active shaping как static label (не editable
  scrolled window); main color = placeholder_color; shadow/outline остаются.
- Hosts: editor `game_ui_input` runtime_frame + draw mesh vertex color;
  native `ui_cache` snapshot/prepared glyphs/placeholder color; web использует
  `snapshot_with_text()` автоматически. 15 новых тестов (serde/validation,
  runtime placeholder/read-only/checkpoint, localization, editor/native draw),
  gameplay 1354, editor ui_ 104, native ui 15, web 24, wasm check.
- Ограничения: placeholder unfocused-only, не локализуется, требует
  same-owner UiText; read-only silent (AccessKit still advertises actions, no
  readonly node flag); visibility derived после restore; web compile-level
  only.

## Аудио: AudioSource.play_on_awake и play_source/Play()

- `AudioSource.play_on_awake: bool` default true, omit в JSON при true;
  legacy exact. `false`: active source на первом sync не auto-admit — без
  voice/cursor/deferred/seat/eviction; descriptor/range всё ещё валидируются.
  Поздний sync false→true запускает через обычный admission; true→false не
  останавливает уже играющий voice.
- Runtime: `play_source(owner) -> Result<bool, GameplayError>` + aliases
  `source_play`, `restart_source`; `source_play_on_awake`,
  `source_wants_play`, `source_playing` alias. `Ok(false)` только unknown
  owner; `Ok(true)` = owner теперь хочет играть (playing/restarted/deferred).
  Живой voice: restart (Unity Play): новый VoiceId, cursor 0, container
  selection advances, pause override cleared. Stopped/completed: старт с
  pending seek или playable start/range start; descriptor/reverb/filter/
  spatial state переприменяются; container: первый Play никогда не
  стартовавшего play_on_awake=false сохраняет staged start_index pick,
  последующие — advances. Deferred: retry admission с waiting selection/
  pending seek; при проигрыше остаётся deferred. Admission зеркалит sync
  ranking (paused → priority → newest → owner), вытесненные victims
  останавливаются и считаются в voice_evictions.
- One-shot completion переводит intent в Stopped после render; play_source
  затем restarts from beginning/pending seek. Removed+readded сбрасывает
  playback state. Checkpoint: optional per-source `playback:
  {playing,started}` только когда нельзя вывести из legacy (на практике
  play_on_awake=false source, явно проигранный и остановленный); legacy
  live/deferred/stopped/completed bytes идентичны; restore валидирует.
- 18 новых тестов (playback_tests), audio 226, full gameplay 1361 +
  integration 50. Summary `game.audio-source.v1` дополнен.
- Ограничения: live voice Play() = restart; restored voice-less sources
  переопределяют scene-owned range/cone/occlusion только на следующем sync;
  no ADSR.

## Web pointer hover/pressed + host startup locale

- Web pointer lifecycle: `pointermove` (mouse/pen) → DOM client→backing-store
  mapping (canvas rect/DPR) → `Interface::pointer_move`; pointerout/leave →
  leave/cancel; pointerdown → press (pressed colour, focus, slider drag, no
  activation); pointerup → refresh/move/release/click_dropdown/action dispatch
  (same order as click_with_caret); следующий DOM click suppressed, touch
  path (`project_game_click`) не изменён; blur → `ui.cancel()`. Новые wasm
  exports `project_game_pointer_{move,leave,down,up,cancel}`; listeners на
  document сравнивают live canvas (restoreGraphics safe).
- Web startup locale: `navigator.language` при open_scene применяется ТОЛЬКО
  если в сцене нет active `LocalizationLocale` (authored selector wins), до
  fonts/audio/graphics preload; in-session scene transitions тоже. Native:
  `LC_ALL`→`LANG`, POSIX normalize (`ru_RU.UTF-8`→`ru-RU`), `C/POSIX`/
  malformed ignored; применяется в `build_for_loaded` до models/fonts/UI;
  checkpoint restores skip (saved state preserved).
- Новый `switch_loaded_scene_locale_for_tag(loaded, tag)`: wrap round-15
  match+switch с deterministic identity `runtime-locale-NNNNNN` (иначе
  `LoadedScene::capture` падал на unmapped live object); hosts используют его.
- E2E Chrome CDP WebGL+WebGPU: hover/pressed/leave/press cancel/blur/DOM
  click de-dup, touch regression, locale `ru-RU→ru`, authored `zh-Hans` wins,
  `ja-JP` none, `zh-Hans-CN→zh-Hans`, `en-US→en`; existing browser test
  webgl-animation-skin PASS. Web lib 32 (+8), native lib 113, wasm check/build.
- Ограничения: touch без hover/pressed (tap path unchanged); mouse/pen only;
  no pointer capture; web hover использует last rendered layout; no tooltip
  hover timer; no mouse scroll content/scrollbar drag/wheel/pinch (slider drag
  works); locale startup — default only, no persisted preference, no
  `LC_MESSAGES`/`navigator.languages`; runtime-locale selector persisted in
  captures.

## Проверка

- Temp worktrees: gameplay 1354/1361, editor ui 104, native 113, web 32,
  audio 226.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7462 passed, 0 failed,
  433 ignored**. Под line budget вынесены `ui_scene/text_input.rs`; web
  `project_game.rs` ужат до 1500. Legacy audio checkpoints без optional clip
  остаются restorable (missing clip допускается для voice-less source;
  editor archive accounting учитывает только реально использованные PCM).
