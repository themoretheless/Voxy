# Unity parity, раунд 19: UI rich-text цвета, AudioSource ignoreListenerPause/Volume

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-18-2026-12-18.md](unity-parity-round-18-2026-12-18.md).
MCP-каталог 112 → **113** схем (`game.ui-rich-text.v1`).

## UI: rich-text color tags

- Новый marker-компонент `UiRichText` (`game.ui-rich-text.v1`) на same-owner
  `UiElement` (textless no-op; `UiTextInput` owner отклоняется). Разметка:
  `<color=#RGB|#RRGGBB|#RRGGBBAA>`, `</color>`, 22 named colors; tag names/hex
  ASCII case-insensitive, whitespace around `=`/before `>` допустим; `<<` =
  literal `<`; unclosed color extends to end; unmatched close/malformed tags
  остаются literal; nested colors override; adjacent equal spans coalesce.
- Spans: `UiElementSnapshot.rich_text: Option<Box<[UiRichTextSpan]>>` — sorted
  non-overlapping UTF-8 byte ranges over stripped text; `Some(empty)` при
  component без тегов; `None` когда component отсутствует. Snapshot
  `UiText.content` = stripped plain text (shaping/labels/accessibility),
  authored scene не меняется. Parsing после localization/format; pseudo
  сохраняет valid color tags. Alpha: tag RGB, alpha = tag_alpha × UiText.color
  alpha (snapshot уже включает CanvasGroup alpha); вне span — ровно
  UiText.color; shadow/outline passes используют свои цвета.
- `PlacedGlyph.cluster` теперь гарантированно UTF-8 source byte offset и для
  wrapped paragraph layouts (`line_source_offsets`), docs+test; hosts
  мапят glyph→span по cluster. `voxy_render::LabelGlyph.color:
  Option<[f32;4]>`; per-glyph tint в upload/cache key (None сохраняет
  legacy cache key/vertices).
- Hosts: editor `ui_draw.rs` per-glyph main-pass color (decorations
  untouched); native `render.rs` shared `ui_text_pass_glyphs`; web
  `game_ui.rs` тот же helper. Legacy text bit-identical.
- Snapshot literals `rich_text: None`; `UiTextInput`/tooltips/hints/plain
  accessibility strings не rich (mirrored accessibility labels stripped).
  Text budget считает source text до stripping; snapshot preparation
  revalidates stripped text + spans. Checkpoint optional `rich_text`
  (serde default/skip None), legacy JSON byte-identical.
- 25 новых тестов: parser/hex/named/nesting/malformed/escape/UTF-8/alpha/
  CanvasGroup, extraction, legacy, validation, snapshot_with_text, hints,
  accessibility, localized+format+argument+pseudo, budget, checkpoint,
  wrapped-line cluster, per-glyph draw/layer/legacy bit parity. voxy_text 25,
  voxy_render 419, gameplay 1436, editor 804, native 124, web 41.
- Ограничения: только color markup (нет b/i/size/material/quad, #RGBA,
  entities); malformed tags literal; cluster на границе span берёт цвет
  первого source byte; `UiRichText` на UiTextInput — ошибка extraction;
  tooltips/dropdown остаются plain; нет GPU pixel-diff.

## Аудио: AudioSource.ignore_listener_pause / ignore_listener_volume

- `AudioSource` новые serde-default bool поля (false, skip): `ignore_listener_pause`,
  `ignore_listener_volume`; getters `source_ignore_listener_pause/volume`,
  local setters (overwritten next sync; unknown owner Ok(false)).
- Pause: при `listener.pause` и наличии unpaused live voice с
  ignore_listener_pause, остальные unpaused live voices временно
  `Mixer::pause(voice,true)` на один render и восстанавливаются после;
  voice ids, `mixer.paused`/is_source_playing/source_paused, admission и
  checkpoints остаются на legacy state. Если таких голосов нет — точный
  старый путь: fill silence без mixer call/advance. `set_source_paused`,
  inactive scene, spatial-without-listener gate по-прежнему паузят
  ignoring source.
- Volume: при volume==1 или отсутствии unpaused live ignore-volume voice —
  точный старый `Mixer::render` + post-multiply. Иначе — per-voice scaled render:
  `Mixer::render_scaled(output, |VoiceId| f32)`; ignoring voices scale 1,
  остальные dry + reverb-send contribution умножаются на listener.volume до
  shared sum/reverb/clamp; volume=0 оставляет ignoring voices слышимыми,
  остальные zero. Без restart, следующий render применяет.
- Checkpoint: поля в descriptor JSON (false omitted), legacy wire
  восстанавливает false, байты идентичны; paused checkpoint with ignoring
  voice продолжается bit-exact; in-flight ramp checkpoint wire совпадает с
  volume1.
- 14 новых gameplay тестов + 2 voxy_audio `render_scaled` теста; audio 254,
  gameplay 1431, voxy_audio 112, editor 801.
- Ограничения: shared post-mix reverb mixer-global — wet input scaled per
  voice, но уже ringing tail не перемасштабируется; пока ignoring voice
  рендерится при pause, bus gain ramps и shared reverb advance (остальные
  голоса freeze); volume scaling pre-reverb/clamp (dry эквивалентность лишь
  приближённая в mixed/reverb); local ignore setters перезаписываются sync.

## Проверка

- Temp: gameplay 1436/1431, voxy_text 25, voxy_render 419, editor 804,
  native 124, web 41, voxy_audio 112.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7572 passed, 0 failed,
  433 ignored**.
