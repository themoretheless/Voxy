# Unity parity, раунд 25: UI text spacing, particle CustomData и Lights

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-24-2026-12-18.md](unity-parity-round-24-2026-12-18.md).
MCP-каталог 113 → **114** схем (`game.ui-text-spacing.v1`).

## UI: UiTextSpacing line/character spacing

- Новый компонент `UiTextSpacing` (`game.ui-text-spacing.v1`) на same-owner
  `UiElement`: `line_spacing: f32` 0.5..=3 default1.0 (множитель высоты строки),
  `character_spacing: f32` -10..=50 default0.0 (доп. logical px advance после
  glyph); same-owner UiElement required; inactive validated; textless no-op.
  Exports `UiTextSpacing`, `UI_TEXT_SPACING_SCHEMA`, MIN/MAX константы.
- `voxy_text`: `TextSpacing { character_spacing, line_spacing }`, `NONE`,
  `line_height(size)`, backward-compatible `*_with_spacing` variants
  (`prepare`, `prepare_bidi`, `prepare_paragraph`, `prepare_fallback`,
  `prepare_paragraph_fallback`, `prepare_editable`); old методы делегируют
  `NONE` → legacy output bit-identical.
- Snapshot `UiElementSnapshot.text_spacing: Option<UiTextSpacing>`;
  `text_line_height()` = paragraph_line_height(size)×line_spacing; rich-text
  underline/strike line recovery использует его. `prepare_ui_text*` применяет
  spacing во всех путях (editable, single-line, wrapped); cache key включает
  spacing bits; invalid rejects. Character spacing feeds glyph advances/spans/
  advance, wrap measurement, editable scroll, caret positions, click/selection
  boundaries (включая fallback logical click). Checkpoint `Layout.text_spacing`
  optional (skip None; legacy JSON), validated.
- Schema sample `{"line_spacing":1.25,"character_spacing":2.0}`; count 114
  (mcp/schemas.rs/mod.rs/tools/docs). 17 новых тестов: legacy exact, line
  baselines/wrapped/newline/fallback, character advance/carets/click/wrap,
  mixed-bidi, negative/overflow bounds, serde/validation/same-owner/inactive,
  rich decorations, checkpoint roundtrip/tamper. voxy_text 30, gameplay 1577,
  editor 815, native 134, web 49.
- Ограничения: нет word_spacing; spacing per shaped glyph (не per Unicode
  cluster/kerning pair); negative spacing clamps effective advance at zero
  (monotonic pen); spacing element-level (не per rich-text span); UiTextScale
  не масштабирует character_spacing; нет editor MCP ui_edit args/виджета;
  Python E2E не запускались; ui_scene ~1478 prod (мало headroom).

## Частицы: CustomData и Lights (последние отсутствующие модули)

- `ParticleModule3D::CustomData { vector0, vector1, vector2, vector3: [f32;4] }`
  (tag custom_data; defaults [1;4]; finite |v|≤1e6). На spawn назначает
  константный payload в параллельное хранилище `Vec<Option<[[f32;4];4]>>` (не
  в Particle3D); last-authored module wins. API:
  `particle_custom_data(index) -> Option<&ParticleCustomData3D>`,
  `custom_data() -> &[Option<ParticleCustomData3D>]`; missing module ⇒ None.
  `ParticleEmitParams3D::custom_data: Option<ParticleCustomData3D>` override.
  Survives prewarm/Local/trails/trigger; compaction sync с particles;
  clear/stop(clear), spawn/emit, module list changes affect only future spawns.
- `ParticleModule3D::Lights { color:[f32;4], range 0..1000 default5,
  intensity 0..1000 default1, max_lights 1..64 default8, use_particle_color,
  size_affects_range, alpha_affects_intensity }`; last authored wins. Produces
  bounded derived list `ParticleLight3D { owner, emitter, particle, position,
  color, intensity, range }` — oldest-first до max_lights на эмиттер, глобально
  `MAX_PARTICLE_LIGHTS=64`; color/intensity/range из host-visible
  color→end_color, alpha×(1−progress), size→end_size; dead/zero-alpha skip;
  пересчёт после step/prewarm/build/sync/spawn/burst/emit/set_emitter/clear.
  API-only: хосты пока не рендерят lights. `particle_lights() -> &[...]`.
- `particles_3d.rs` read-only queries moved в `particles_3d/queries.rs` под
  line budget (particles_3d.rs 1424 prod); new modules custom_data.rs (106),
  lights.rs (255), queries.rs (111); tests custom_data 12 + lights 13.
  ParticleModule3D schema sample дополнен обоими модулями (16/16); summary
  `effects` не менялся. 274 particles_3d, gameplay 1591 temp.
- Ограничения: Lights API-only (no host renderer/shadows/attenuation);
  oldest-first selection и last-authored wins — Voxy definitions; visible
  color includes fade; size_affects_range can exceed 1000; CustomData not on
  Particle3D; no per-component curves/random modes; no lights ratio/prefab/
  multipliers.

## Проверка

- Temp: gameplay 1577/1591, voxy_text 30, editor 815, native 134, web 49.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7758 passed, 0 failed,
  433 ignored**. Particle queries вынесены в `particles_3d/queries.rs` под
  line budget.
