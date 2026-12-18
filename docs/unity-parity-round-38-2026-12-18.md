# Unity parity, раунд 38: UiAspectRatioFitter, VideoPlayer audio metadata

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-37-2026-12-18.md](unity-parity-round-37-2026-12-18.md).
MCP-каталог 118 → **119** схем (`game.ui-aspect-ratio-fitter.v1`).

## UI: UiAspectRatioFitter

- Новый `UiAspectRatioFitter` (`game.ui-aspect-ratio-fitter.v1`, deny_unknown,
  serde default): `aspect_ratio: f32` 0.01..=10000 (default1.0), `mode:
  UiAspectMode { width_controls_height (default), height_controls_width,
  fit_in_parent, envelope_parent }` (snake_case); same-owner UiElement required;
  validated inactive; image/text не требуются; absent = legacy exact. Exports:
  `UiAspectRatioFitter`, `UiAspectMode`, `UI_ASPECT_RATIO_FITTER_SCHEMA`, MIN/MAX/
  DEFAULT_UI_ASPECT_RATIO, MAX_UI_ASPECT_FIT_EXTENT=1_000_000,
  `UiAspectRatioFitter::fitted_rect(rect,parent_rect) -> Option<[f32;4]>`.
  Schema sample `{"aspect_ratio":1.7777778,"mode":"fit_in_parent"}`; catalog
  118→119 во всех шести count местах.
- Fit применяется внутри `extract_scene_ui` parent-chain loop после layout
  groups и pre-fit validation: WCH сохраняет top-left (h=w/aspect); HCW top-left
  (w=h*aspect); fit/envelope — относительно containing UiElement rect (viewport
  для roots), по центру. Дочерние элементы re-normalized относительно fitted
  parent rect; clip = ancestor ∩ rect (envelope клипается parent/viewport).
  Derived extents > 1e6 → uniform scale (centered modes сохраняют центр, WCH/
  HCW top-left); invalid/zero parent/nonfinite → no-op (authored rect).
- `UiElementSnapshot.aspect_ratio_fitter: Option<...>`; registered scene
  presentation; `snapshot_matches_layout`: если у любой стороны есть fitter,
  live rect/clip заменяются admitted перед сравнением (derived geometry
  ignored); descriptor по-прежнему ловит edits. Checkpoint `Layout.
  aspect_ratio_fitter` optional (legacy None, validated, no resolved geometry
  key; existing rect/clip — fitted values; restore fresh extract match).
  Localization: fit после localized descriptors.
- Hosts без изменений логики (snapshot rect/clip consumed): editor ui_draw,
  native, web, text/caret/tooltip/scrollbar/overlay; только snapshot literals
  `aspect_ratio_fitter: None`. Pointer hit/raycast/tooltip anchor используют
  fitted rect.
- 19 новых тестов (16 gameplay: 12 модульных всех 4 modes/родитель/viewport/
  children/clip/image patches/prepared text/caret/clamp/no-op/legacy/localized;
  runtime pointer/raycast/tooltip/snapshot match/2 checkpoint; 3 editor schema/
  portable restore/mesh fitted rect). gameplay 1798, editor 857, native 158,
  web 90 temp.
- Ограничения: post-layout adjustment — fitted элемент в UiLayoutGroup
  сохраняет authored slot, siblings/auto-size не re-flow; fit/envelope target —
  containing UiElement rect, не scroll viewport (scroll offset/zoom всё ещё
  применяется к child placement); children re-normalized, не independent
  layout; uniform 1e6 clamp может терять envelope coverage на экстреме;
  snapshot_matches_layout игнорирует derived rect/clip только для самого fitted
  owner; no editor text-archive change; no GPU pixel diff.

## VideoPlayer: audio output/track metadata

- `VideoAudioOutputMode { none (default), audio_source, direct }`; новые
  serde-default поля `VideoPlayerElement`: `audio_output_mode`, `audio_track_count:
  u16` 0..=64 (default0), `controlled_audio_track_count: u16` (≤ track_count),
  `controlled_audio_tracks: Vec<u16>` (indices < track_count, len ≤
  controlled_count; unlisted slots map to themselves), `mute: bool` (default
  false), `volume: f32` 0..=1 (default1.0). Legacy JSON byte-identical; unknown
  enums/out-of-bound values reject.
- `VideoPlayerState` + `VideoMetadata` + getters `SceneVideoRuntime::{audio_output_
  mode, audio_track_count, controlled_audio_track_count, controlled_audio_tracks,
  controlled_audio_track(owner,slot), mute, volume}`; metadata-only: no decode/
  mix/output, no clock/picture/event changes, never checkpointed (derive
  descriptor on sync/step/restore); editor/native checkpoint fixtures include
  non-default audio metadata and asserts keys absent.
- Exports `VideoAudioOutputMode`, `MAX_VIDEO_AUDIO_TRACKS=64`,
  `MIN/MAX_VIDEO_VOLUME`; `VideoPlayerState/Event` moved to `ui_runtime/video/
  state.rs` (video.rs 1438 prod; state now Clone+PartialEq, not Copy).
  Schema summary обновлён; sample остаётся с audio defaults (omitted).
- 3 новых gameplay-теста + расширенные checkpoint tests; gameplay video 64;
  full workspace 8059 temp.
- Ограничения: no audio decoding/mixing/playback/track-enable state/per-track
  mute/volume/AudioSource targets/audio events; `audio_track_count` authored
  (no container); controlled_count ≤ audio_track_count; state no longer Copy.

## Проверка

- Temp: gameplay 1798, editor 857, native 158, web 90; full workspace 8059.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8078 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
