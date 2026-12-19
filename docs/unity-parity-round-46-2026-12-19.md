# Unity parity, раунд 46: HRTF profile с FIR-конволюцией в spatial audio

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-45-2026-12-19.md](unity-parity-round-45-2026-12-19.md).
MCP-каталог 120 → **121** схема (`game.audio-hrtf-profile.v1`).

## HRTF profile: authoring / extraction

- Новый serde-компонент `AudioHrtfProfileElement` (`game.audio-hrtf-profile.v1`,
  deny_unknown_fields) на same-owner `AudioListener`: `directions: 1..=64`
  из `HrtfDirection { azimuth_deg −180..=180, elevation_deg −90..=90,
  left_taps/right_taps 1..=32, finite, |tap|≤8 }`, `enabled: bool` default
  true. Валидируются все descriptors даже disabled/inactive; owner без
  AudioListener отклоняется; disabled profile ignored at selection.
- `source_hrtf_direction_degrees` (azimuth 0 ahead, +90 right, ±180 behind;
  elevation +90 up), `hrtf_angular_distance_degrees` (great-circle),
  `select_hrtf_direction` (nearest; lowest index tie; без интерполяции),
  `source_hrtf_cue`, `blend_hrtf_taps`/`blend_hrtf_raw_taps`.
- Extraction: `SceneAudioSnapshot::hrtf_profile`, per-source
  `AudioSourceSnapshot::hrtf: Option<AudioHrtfCue{direction_index, raw taps}>`
  для spatial sources. `spatialize` остаётся metadata и profile не гейтит.

## Mixer: FIR

- `voxy_audio/src/hrtf.rs`: `HrtfTaps` (`new/validate/getters/max_taps/
  tail_samples`), `AUDIO_HRTF_MAX_TAPS=32`, `AUDIO_HRTF_TAP_LIMIT=8.0`.
- `Mixer::set_voice_hrtf(id, Option<HrtfTaps>)` / `voice_hrtf(id)`; per-voice
  causal stereo FIR над mono `(L+R)/2` (left_taps→ear0, right_taps→ear1).
- While active FIR **заменяет** analytic ITD/head-shadow/pinna/notch для этого
  voice; analytic state untouched и возобновляется при clear. Authored filters/
  spatial low-pass идут до FIR; gain/channel/bus/reverb/doppler после.
- Lifecycle: activation clears history; retune сохраняет newest mono history;
  seek/range reset; loop-enable during drain retains; clear during drain
  releases when no other tail; retune during drain re-arms tail; non-looping
  drain добавляет max(taps)−1 frames (плюс filter tail).
- Checkpoint: `VoiceCheckpoint::{hrtf_left_taps, hrtf_right_taps, hrtf_state}`
  (tap f32 bits + canonical oldest→newest base64 mono history length max(taps),
  finite ≤1e6); all-or-none; legacy absent → exact bypass; no-HRTF mixers
  serialize none. Runtime `VoiceWire` mirror; `valid_source_hrtf` rejects HRTF
  with zero spatial weight или non-bypassed analytic cues.

## Runtime semantics

- `spatial_route` принимает `hrtf: bool`. Effective weight >0: taps crossfade
  к identity по spatial_blend (`w*tap`, first tap `+= 1−w`); analytic azimuth
  pair, elevation ILD, spread, ITD, head-shadow, pinna/notch заменяются
  uniform `distance_attenuation × cone × occlusion` gain (без double pan) + FIR.
  `pan_stereo`, voice/bus gain, reverb send, Doppler/speed, spatial low-pass и
  air/occlusion muffle остаются. `spatial_blend: Some(0.0)` — exact legacy 2D
  route (no HRTF installed; bit-identical); `Some(1.0)` — authored taps exactly;
  partial weight crossfades taps и uniform gain от [1,1]. `spread` ignored в
  HRTF mode (documented).
- Direction/profile/disable/re-enable/motion changes retune live voice без
  restart. Getters `SceneAudioRuntime::source_hrtf_direction(owner)`,
  `source_hrtf_taps(owner)`. Restore: effective taps/history continue
  bit-exactly via valid_source_hrtf; direction getter None until next sync
  (direction index не на wire; profile scene-side). play_source/spatial
  reapply reinstall taps.
- Budget moves: `source_azimuth_radians` → `audio_scene/pinna.rs`; `FiltersWire`
  conversions → `audio_runtime_checkpoint/filter_wire.rs`; audio_scene1486,
  checkpoint1401, audio_runtime1383, hrtf modules 318/311 prod.
- Tests: voxy_audio 122 (+9 HRTF: validation, impulse per ear + analytic
  replacement, mono mix/asymmetric taps, 32-tap tail, seek/retune, drain
  rearm/clear, gain/bus/scaled, checkpoint roundtrip/tamper, pending-tail);
  gameplay 1908 (+6 scene +7 runtime: selection/extraction, direction change,
  disable/re-enable, spatial_blend 0/0.5/1, gain/bus/reverb, checkpoint/tamper/
  legacy JSON, moving source+Doppler); editor 877; voxy_mcp 6; schema
  `game.audio-hrtf-profile.v1` added; catalog 121.
- Ограничения: nearest-direction only (без интерполяции); taps verbatim (no
  normalization/time alignment); HRTF заменяет весь cue stage (spread и
  equal-power/ILD не поверх — avoid double ILD); checkpoint хранит taps/history
  (не profile/direction; direction re-derived next sync); local
  set_source_spatial(true) из non-spatial at extraction получит HRTF только на
  следующем sync; profile validation scene-side (checkpoint не cross-check
  profile).

## Проверка

- Temp: audio 122, gameplay 1908, editor 877, voxy_mcp 6; clippy/fmt/wasm/
  depgraph/boundaries OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8267 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
