# Unity parity, раунд 33: AudioSource custom rolloff + spatialize metadata, rich-text `<i>`

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-32-2026-12-18.md](unity-parity-round-32-2026-12-18.md).
MCP-каталог остаётся **116** (новых authored-схем нет).

## Аудио: custom rolloff curve, spatialize metadata

- `AudioRolloffMode::Custom` (`"custom"`): `AudioSource.rolloff_custom_curve:
  Vec<f32>` serde default skip empty; 1..=32 finite anchors 0..=1, required
  non-empty for Custom; linear interpolation over uniform anchors at
  `t=clamp((distance-near)/(far-near),0,1)`, endpoints hold (t=0 first, t=1
  last, в т.ч. вне near/far); 1 anchor = constant. Anchor shape validated во
  всех режимах (строже), non-custom attenuation curve игнорирует bit-for-bit.
- Sampled value — base distance attenuation 0..=1, затем
  `base.powf(rolloff_factor)` как existing modes (factor=1 bit-exact), затем
  existing min_volume/max_volume clamp. `Custom` через curve-less
  `AudioRolloffMode::attenuation*` defensively 0.0; правильный путь
  `attenuation_with_rolloff_factor_and_curve`/`AudioSource::distance_attenuation`.
- `AudioSource.spatialize: bool` default false и `spatialize_post_effects: bool`
  default false — metadata-only (Voxy всегда применяет analytic spatializer при
  ненулевом spatial weight, плагинового HRTF/post-effect stage нет); serde
  skip false; validated/extracted/checkpointed; getters/setters.
- API: `AudioRolloffMode::Custom`, `attenuation_with_rolloff_factor_and_curve`,
  `AUDIO_ROLLOFF_CUSTOM_CURVE_MAX_ANCHORS=32`, `rolloff_custom_curve_valid`,
  `AudioSource::{rolloff_custom_curve, spatialize, spatialize_post_effects}`;
  runtime `source_rolloff_custom_curve`, `source_spatialize`,
  `source_spatialize_post_effects`; setters `set_source_rolloff_mode`,
  `set_source_rolloff_custom_curve`, `set_source_spatialize`,
  `set_source_spatialize_post_effects`.
- Schema `game.audio-source.v1` summary/sample обновлены (sample: custom curve
  [1,0.5,0], both flags true); catalog 116. 11 новых тестов (4 scene + 7
  runtime): interpolation endpoints/mid/clamp/one anchor/out-of-range, custom at
  near/mid/far, rolloff_factor/min/max volume composition, legacy modes exact,
  mode switch, serde/validation, checkpoint; audio 297, gameplay 1744, editor
  schema 19, editor 836 temp.
- Ограничения: uniform-anchor piecewise-linear кривая (не Unity AnimationCurve
  tangents/key handles); Custom требует non-empty (1 anchor allowed); anchors
  валидируются даже в других режимах; spatialize flags ничего не меняют (нет
  HRTF plug-in/post-effect stage/inspector UI); checkpoint — descriptor field,
  не отдельный numeric wire; docs says 1496 production lines at checkpoint.

## UI: rich-text `<i>` faux italic

- `UiRichTextSpan.italic: bool` serde default skip false; `<i>...</i>` (ASCII
  case-insensitive, те же whitespace/unclosed/crossing/malformed rules как
  u/s/b); отдельный стек; italic в valid()/coalescing; `UiRichTextStyle.italic`
  + `italic_shear()`; `main_text_glyph_style` exposes it; color unchanged;
  pseudo `rich_text_tag_len` recognizes `<i>`, checkpoint uses valid(), a11y
  stripped text.
- Shared geometry: `UI_RICH_TEXT_ITALIC_SLANT=0.2`,
  `ui_rich_text_italic_shift(height)=0.2*height`; новых экспортов
  `voxy_render::{UiGlyphQuad, push_ui_glyph_quad, LabelGlyph::shear}`,
  `SpriteBatch::push_polygon`; shear — main-pass glyph quad: top edge shifted
  right by 0.2*glyph height, bottom edge fixed (pivot = glyph quad bottom edge,
  не typographic baseline). Shadow/outline без shear; bold copies shifted by
  bold offset и sheared; legacy shear==0 path bit-for-bit; clip — exact
  Sutherland–Hodgman clip sheared parallelogram (≤8 vertices), fan triangulation,
  UV inverse shear; sheared batches get doubled budget only when shear present.
  Underline/strikethrough остаются горизонтальными; caret/selection не тронуты.
- Hosts: editor ui_draw (3 tests), native render.rs (1 test), web game_ui
  wasm-checked; shared helper/constant. `voxy_render::ui_overlay` 5 tests.
  Schema summary includes `<i>` wording; catalog 116.
- 11 новых тестов: parser/extraction/checkpoint/accessibility/pseudo,
  sheared geometry/clip/bold+italic/legacy, editor, native wiring. gameplay
  1736, render 423 (76 ignored), editor 839 (62 ignored), native 152 (8 ignored)
  temp. Native render.rs 1494 prod.
- Ограничения: shear pivot per-glyph bottom edge (descenders pivot at ink bottom
  not baseline); underline/strike horizontal; no GPU/offscreen pixel readback
  (web wasm compile only); editor ui_probe visibleBounds still legacy unsheared
  glyph_geometry.

## Проверка

- Temp: gameplay 1744/1736, editor 839/836, native 152, render 423, audio 297.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7989 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
