# Unity parity, раунд 27: AudioReverbZone presets и UiSpriteTransition (Selectable SpriteSwap)

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-26-2026-12-18.md](unity-parity-round-26-2026-12-18.md).
MCP-каталог 114 → **115** схем (`game.ui-sprite-transition.v1`).

## Аудио: AudioReverbZone presets

- `AudioReverbPreset` (24 snake_case варианта: default, generic, padded_cell,
  room, bathroom, livingroom, stoneroom, auditorium, concerthall, cave, arena,
  hangar, carpeted_hallway, hallway, stone_corridor, alley, forest, city,
  mountains, quarry, plain, parking_lot, sewer_pipe, underwater; `ALL`).
  Документированная Voxy-аппроксимация I3DL2/EAX anchors: damping=clamp01(1−
  decayHFRatio); absorption=clamp(0.1+0.4*(1−decayHFRatio),0.1,0.5); cube
  room_size из Sabine/Eyring для decayTime (cap 20 m, при cap absorption
  пересчитывается; Arena/Hangar RT60 saturates 5.09 s); wet=clamp01(0.63*
  10^((room+reverb)/2000)); pre_delay=min(0.25, reflectionsDelay+reverbDelay);
  falloff=5.0m. Default = legacy Voxy defaults.
- `AudioReverb.preset: Option<AudioReverbPreset>` (serde default skip None) +
  `from_preset`, `effective()`/`resolved()`; manual Deserialize view: preset-only
  `{"preset":"cave"}` fills omitted raw fields from row; legacy strictness и
  defaults (damping/pre-delay/falloff 0.0) сохранены. При preset Some все raw
  поля игнорируются (включая validation); без preset legacy exact.
- Effective resolution feeds valid(), rt60_seconds(), settings(), extraction,
  zone bounds/volume/falloff selection, snapshot ReverbSettings, checkpoint;
  `AudioReverbPreset` re-exported. Schema `game.audio-reverb.v1` summary
  обновлён (sample остаётся legacy default без preset; count 114).
- 5 новых тестов: preset mapping/validation, precedence over raw/invalid name,
  zone selection effective room/bounds, checkpoint effective settings,
  schema preset-only roundtrip. gameplay lib 1641 temp, editor 818.
- Ограничения: approximation (не Unity bit-exact); roomHF/roomLF/diffusion/
  density/HF/LF refs и Unity Off/User/legacy Drugged/Dizzy/Psychotic не
  моделируются; Default = Voxy legacy; room_size — acoustic-equivalent cube
  (bathroom ~18.6m); Arena/Hangar RT60 cap; raw поля игнорируются пока preset
  задан; editor sliders редактируют raw поля без эффекта до сброса preset.

## UI: UiSpriteTransition (Selectable SpriteSwap)

- Новый `UiSpriteTransition` (`game.ui-sprite-transition.v1`) на same-owner
  `UiElement` + `UiImage`/`UiSpriteImage`: `normal: String` (required),
  `hover/pressed/disabled: Option<String>` (fallback normal); имена ссылаются
  на активные same-scene `UiSpriteElement`; все owners (вкл inactive)
  валидируются. `UI_SPRITE_TRANSITION_SCHEMA`, `UiSpriteTransition` exported;
  registered in scene presentation.
- Runtime: same target priority as UiButtonTransition (Disabled > Pressed >
  Hovered > Normal: pointer/keyboard/CanvasGroup interactable); instant swap
  snapshot image texture/uv_min/uv_max/borders/source_size/
  pixels_per_unit_multiplier из выбранного sprite; authored UiImage tint/mode/
  fill/aspect/tile/ppu сохраняются, CanvasGroup alpha × tint один раз.
  `UiSpriteImage` owners accepted (base sprite заменён state sprite). Оба
  transition на одном owner работают вместе. Localized UiLocalizedImage
  texture применяется последним для каждого state; UV/borders от state sprite.
- Getors: `sprite_transition_state(owner)`, `sprite_transition_sprite(owner)`,
  `sprite_transition_image(owner)`, `has_sprite_transitions()`. Shared solver
  `resolve_transition_targets`/`VisualTargetContext` для color+sprite.
  `snapshot_matches_layout` нормализует color и sprite-transition image;
  editor runtime_frame merges sprite_transition_image и входит в frame path при
  has_sprite_transitions.
- Checkpoint shape не изменён (no new fields): для sprite-transition owners
  checkpoint сохраняет extracted base image; restore re-derives target from
  routers, rebuilds state images, re-applies (restored snapshot == live,
  byte equality tested). No fade (instant).
- 18 новых tests (sprite/checkpoint) gameplay 1655, editor 820 (+frame/portable/
  schema), native 135 (+texture-key/mesh swap), web 49; JS node tests 8;
  wasm check. Schema sample `{"normal":"button","hover":"button_hover",
  "pressed":"button_pressed","disabled":"button_disabled"}`; catalog 115
  (mcp/schemas.rs/mod.rs/tools/docs). ui_runtime 1474, ui_scene 1488 prod.
- Ограничения: instant swap (no fade); snapshot_matches_layout ignores whole
  image for transition owners (all fields state-driven); checkpoint saves base
  image; web wasm32 host test by compile/runtime shared code.

## Проверка

- Temp: gameplay 1655/1641, editor 820, native 135, web 49.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7823 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
