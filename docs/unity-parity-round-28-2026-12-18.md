# Unity parity, раунд 28: VideoPlayer sprite-sheet atlas, AudioLowPass custom cutoff curve

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-27-2026-12-18.md](unity-parity-round-27-2026-12-18.md).
MCP-каталог остаётся **115** (новых authored-схем нет).

## VideoPlayer: texture-atlas / sprite-sheet source

- Новый `VideoSpriteSheet { texture: String, columns: u32, rows: u32,
  frame_count: u32 }` (deny_unknown_fields): texture key по правилам frame keys
  (nonempty, ≤MAX_VIDEO_FRAME_KEY_BYTES, no control chars), columns/rows 1..=16
  (`MAX_VIDEO_SHEET_AXIS`), frame_count 1..=240 и ≤ columns*rows.
  UV row-major от top-left: `uv_min=[col/columns,row/rows]`, `uv_max=
  [(col+1)/columns,(row+1)/rows]`; `frame_uv(frame)`.
- `VideoPlayerElement.sheet: Option<VideoSpriteSheet>` (serde default skip None);
  `frames` now default+skip empty → sheet-only descriptor может опускать frames.
  Sheet Some → frames игнорируется validation/runtime; `frame_count()`/
  `duration_seconds()` sheet-aware; start_frame валидируется по effective count.
- Runtime: `write_video_frame` пишет `UiImage.texture=sheet.texture` и cell
  `uv_min/uv_max` во всех путях sync/step/play/stop/seek/seek_time/seek_relative/
  step_frames/restore; legacy frames path байт-в-байт прежний (UV не трогает);
  non-loop completion держит последний cell; loop wraps; stop rewinds на
  start_frame; source_size/aspect_ratio logic прежняя (sheet не выводит aspect;
  для non-square cells автор задаёт source_size — UV-span fallback rows/columns).
- `snapshot_matches_layout`: новый `video_layout` owner map (refresh+checkpoint
  restore); для video owners игнорируются runtime-written texture (legacy и
  sheet), sheet uv_min/uv_max (только при sheet), aspect_fit/aspect_ratio/
  source_size; borders/tint всё ещё ловят реальные правки. Checkpoint wire-shape
  не менялся (frames_len = sheet frame_count; JSON без sheet/UV; runtime UV
  может сохраниться, restore re-derive cell UV).
- Host preload: web `ui_texture_keys` включает sheet.texture и при sheet
  пропускает stale frames; editor/native snapshot-driven preload получает
  sheet texture через image_texture_keys (tests). Editor checkpoint round-trip
  sheet; native slot roundtrip sheet; wasm check.
- 9 новых sheet тестов: serde/validation boundaries, UV mapping, sync/step/
  seek/step_frames, loop/completion, checkpoint step+seek, legacy UV untouched,
  snapshot_matches_layout, image revision, UI checkpoint UV roundtrip;
  gameplay 1668, editor 824, native 136, web 49. Sheet-only sample
  `{"frames_per_second":12.0,"autoplay":true,"sheet":{"texture":"ui/atlas",
  "columns":4,"rows":2,"frame_count":7}}`; catalog 115. video.rs 1473 prod.
- Ограничения: нет atlas pixel dimensions; aspect-fit только через source_size/
  aspect_ratio/UV-span; video_layout включает всех owners с VideoPlayerElement;
  no sheet_frame_uv getter; web preload test wasm-gated.

## Аудио: AudioLowPassFilter customCutoffCurve

- `AudioLowPassFilter.custom_cutoff_curve: Vec<f32>` (serde default skip empty):
  ≤32 anchors, finite 0..=1; empty = legacy exact; 1 anchor = constant multiplier.
  `AUDIO_LOWPASS_CUTOFF_CURVE_MAX_ANCHORS=32`, `lowpass_custom_cutoff_curve_valid`.
- `t = clamp((distance-near)/(far-near),0,1)` (AudioSource near/far = Unity
  min/max distance); endpoints hold; linear interpolation uniform anchors;
  non-spatial/spatial_blend0/no listener/bad geometry/degenerate → t=0;
  `effective=clamp(cutoff_hz*curve(t),10..=20000)` (`cutoff_hz_at`); zero anchor
  →10 Hz (не silence).
- Ordering: effective применяется к authored lowpass biquad, затем min с
  air-absorption/occlusion-muffle cutoff, Nyquist cap rate*0.45, затем
  существующий spatial_blend log-blend. `source_lowpass` = combined applied
  cutoff; `source_filters().low_pass.cutoff_hz` = authored base, новый
  `applied_cutoff_hz: Option<f32>` — resolved. `set_source_range`/spatial
  recompute; bypass отключает curve cap.
- `LowPassFilterSettings`/`AudioFilterSettings` больше не Copy (Clone);
  `Mixer::set_voice_filters(&AudioFilterSettings)`; `FilterBiquadCheckpoint`
  получил optional curve bits + applied_cutoff_hz (empty/None omitted → legacy
  JSON exact; high-pass rejects; curve↔applied consistency). Exports:
  `AUDIO_LOWPASS_CUTOFF_CURVE_MAX_ANCHORS`, `lowpass_custom_cutoff_curve_valid`,
  `LowPassFilterSettings::{custom_cutoff_multiplier, cutoff_hz_at,
  applied_cutoff_hz}`.
- 9 новых тестов: interpolation/clamp/validation, serde defaults, extraction
  reject invalid, t geometry/degenerate, active curve resolution, near/mid/far/
  local mutations, combination with air+occlusion, checkpoint roundtrip/tamper
  (10 cases), schema docs/sample. voxy_audio 113, gameplay 1666, editor schema
  15. Schema `game.audio-lowpass.v1` summary/sample `[1.0,0.5,0.2]`; count 115.
- Ограничения: normalized uniform-anchor multiplier curve (не absolute-Hz
  AnimationCurve/tangents); double filtering: curve применяется к biquad и к
  spatial cutoff min (constant [1] не равен пустой кривой); spatial_blend<1
  сохраняет log blend; audio_runtime_checkpoint 1494/1500 (без headroom);
  AudioFilterSettings non-Copy API change.
- Runtime wiring: `SpatialRouteInput.custom_lowpass_cutoff_hz`; helpers
  `custom_lowpass_curve_fraction`; `PreparedSource`; start_source_voice/
  reapply_source_spatial_route; apply-settings; source_lowpass getter.

## Проверка

- Temp: gameplay 1668/1666, editor 824, native 136, web 49, audio 113.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7845 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
