# Unity parity, раунд 22: particle Play/Pause/Stop/Emit, rich-text style tags

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-21-2026-12-18.md](unity-parity-round-21-2026-12-18.md).
MCP-каталог остаётся **113** (новых authored-схем нет).

## Частицы: runtime Play/Pause/Stop и Emit API

- `ParticlePlayState { Playing, Paused, Stopped }`; per-emitter runtime override
  (`None` = follow authored `enabled`, `Some(Paused)`, `Some(Stopped)`).
  Effective state: `enabled == false` → Stopped; иначе override или Playing.
  Build/sync: enabled → Playing, disabled → Stopped (legacy disabled behavior
  exact). API: `play(owner)`, `pause(owner)`, `stop(owner, clear: bool)`,
  `clear_emitter(owner)` (== stop clear), getters `emitter_play_state`,
  `is_emitter_playing/paused/stopped`; unknown/inactive → false/None/Ok(false).
- Semantics: `play` Playing — noop; Paused — resume без reset/prewarm; Stopped —
  reset lifecycle clock/accumulators, Playing, prewarm re-run (scene-less) если
  `prewarm && simulation_speed>0`, initial_burst НЕ повторяется; authored
  disabled — noop Ok(true). `pause` только Playing→Paused; замораживает
  emission/lifecycle clock/particles/trails/trigger+collision sampling только
  этого эмиттера. `stop(clear=false)` останавливает emission/сбрасывает clock,
  существующие particles/trails/events продолжают жить; `clear=true` удаляет
  particles/trails/события этого эмиттера (другие не трогает). Override
  сохраняется через неизменный sync/set_emitter/set_enabled и deactivate/
  reactivate; removed drops; global `clear()` сбрасывает overrides к authored
  defaults (+legacy prewarm); inactive/removed недоступны.
- `ParticleEmitParams3D { count=1, position, velocity, lifetime, size, color:
  Option…, rotation=0, angular_velocity=0 }` (serde defaults, deny unknown);
  `ParticleSystem::emit(owner, &params) -> Result<usize>`: count 0..=1024,
  capacity-clamped (includes birth sub-emitter children), unknown/inactive →
  Ok(0), validate before lookup. Defaults: position = last emitter origin;
  velocity = (direction or +Y)×speed (+Local transform/+InheritVelocity);
  lifetime includes LifetimeByEmitterSpeed; size/color emitter defaults; end
  color/size/age-0 curves как legacy spawn. Explicit velocity — world exact.
  No legacy RNG (отдельные random/sprite counters); работает Stopped/Paused/
  disabled (paused создаются age0 и заморожены до play); не двигает clock/
  accumulators/rate; trails 1 point, trigger mask initialized.
- 32 новых теста (19 playback + 13 emit); particle_3d 249, gameplay 1529 в temp.
  Runtime play state/emitted particles не checkpointed (particle checkpoint
  отсутствует, restore rebuilds via build — legacy).
- Ограничения: play from Stopped prewarm scene-less (без WorldCollision/
  ExternalForces); pause применяет accumulated transform delta on resume;
  set_particle/replace не добавлены.

## UI: rich-text `<u>`, `<s>`, `<b>`

- `UiRichTextSpan` теперь `color: Option<[f32;4]>` (style-only spans base
  colour) + serde-default `underline`, `strikethrough`, `bold` (skip defaults;
  старый color-only JSON/shape совместим). `valid()` требует color или ≥1
  style. Parser: `<u>…</u>`, `<s>…</s>`, `<b>…</b>` (case-insensitive, пробел
  перед `>`, same literal/malformed/unclosed/`<<` rules как color); отдельные
  стеки, nested flags union, crossing closes снимают только свой kind; unclosed
  до конца; adjacent runs coalesce только при совпадении color+flags.
  Pseudo/checkpoint/accessibility/validation работают со style spans.
- Shared `UiElementSnapshot::rich_text_decorations`: per-glyph styles по
  `PlacedGlyph.cluster`; линии по glyph geometry + новый
  `voxy_text::paragraph_line_height(size)` (1.2 size rule), каждая wrapped
  line имеет свой baseline. Underline: baseline + max(1,0.1·size), thickness
  clamp(0.08·size,1,3), glyph main color; strikethrough: центр ink band; clip
  text_clip. Contiguous same-color glyphs на линии merge в один quad (omitted
  spaces bridged); per line underline потом strikethrough, top-to-bottom.
  Faux bold: второй glyph copy в +0.5 logical px только в main pass (не font
  weight; shadow/outline не bold).
- Hosts: editor `ui_draw.rs` bold copy (glyph budget 8192×7), decoration mesh
  quads после main text mesh; native `render.rs`/`ui_cache.rs` UiTextOverlayLayer
  Text/Quads intercepts decorations after label main pass (upload_ui_rects);
  web `game_ui.rs` UiTextLayer + upload_ui_text_labels, bold copy + decorations.
  Legacy/no-style labels не добавляют draws/glyph copies (bit parity).
- Web game_ui восстановлен после round21 regression merge: pointer wiring
  (round16), particle overlay/textures/trails (round13/14/18), rich-text colors
  (round19) + новые styles; wasm check снова проходит.
- 16 новых тестов (parser/nesting/crossing/unclosed/malformed/UTF-8/serde/
  checkpoint/pseudo/geometry merge/wrap/clip/bold-only; editor/native host
  decoration order, bold offset/clip/legacy). editor 812, gameplay 1508,
  native 133, render 419, text 25, web host 45.
- Ограничения: faux bold — synthetic second copy; shadow/outline не bold;
  line recovery assumes paragraph baseline rhythm; `UiRichTextSpan.color` стал
  Option; no GPU pixel diff; web host test wasm-only compile.

## Проверка

- Temp: gameplay 1529/1508, editor 812, native 133, render 419, text 25,
  web 45; wasm check OK after game_ui merge.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7683 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
