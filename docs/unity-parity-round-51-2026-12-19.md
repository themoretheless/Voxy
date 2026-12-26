# Unity parity, раунд 51: AudioSampleProvider — процедурный waveform-источник

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-50-2026-12-19.md](unity-parity-round-50-2026-12-19.md).
MCP-каталог 125 → **126** схем (`game.audio-sample-provider.v1`).

## AudioSampleProviderElement

- Новый serde-компонент `AudioSampleProviderElement` (`game.audio-sample-provider.v1`,
  deny_unknown_fields) на same-owner `AudioSource`: `waveform: Sine (default) |
  Square | Triangle | Saw` (`sawtooth` alias), `frequency_hz` 1..=20000
  default440, `duration_seconds` 0.01..=60 default1.0, `sample_rate_hz`
  8000..=48000 default48000, `amplitude` 0..=1 default1.0; validated all owners
  (active/inactive); same-owner AudioSource required. Exports
  `AudioSampleProviderElement`, `AudioSampleWaveform`,
  `AUDIO_SAMPLE_PROVIDER_SCHEMA`, bound constants, `AUDIO_SAMPLE_PROVIDER_MAX_FRAMES`.
- Precedence: provider **overrides** `AudioSource.asset`; non-empty asset still
  validated but ignored. Empty asset allowed только с provider; asset-less source
  без provider — прежняя ошибка. Provider + `game.audio-random-container.v1` на
  одном owner rejected (extraction/runtime/checkpoint).
- Length: `round(sample_rate*duration)`; >480000 frames → extraction/sync error
  (не clamp). При другом mixer rate clip ресэмплируется `resample_filtered` (и
  converted count ≤480000). Phase starters at 0: `p = frac(i*f/rate)`.
  Формулы: sine sin(2πp); square +1 p<0.5 else −1; triangle 4p/2−4p/4p−4;
  saw 2p−1; `amplitude*unit`; identical L/R; naive no band-limiting.
- Changes: any provider field changes `content_revision()` (FNV) → runtime
  treats as asset publication revision (playing voice restarts / normal rules);
  changing ignored asset does not restart. Provider sources never call host
  revision/resolve closures.
- Integration: `AudioSourceSnapshot::sample_provider`, provider-aware
  import_recipes skip, empty playback_assets; runtime `SourceVoice` provider
  preflight/revision + clip synthesis before normal mixer path; so normal
  looping/gain/pitch/seek/range/spatial/reverb/priority/playOnAwake/play_source
  работают. `voxy_audio::Clip::frames()` accessor.
- Checkpoint: optional per-source `sample_provider` wire (legacy omitted →
  byte-identical); voice clip key deterministic `voxy-sample-provider:<owner>:
  <rev16>`; checkpoint bypasses host identify_clip for provider clips; prepare
  re-synthesizes from saved descriptor; revision/descriptor/container tamper
  rejected; editor/audio_play + checkpoint continuation bit-exact.
- Web `project_game/sound.rs`: provider-only scenes set clock_started (no
  imported clips). Editor `audio_play.rs` provider-only play/checkpoint test.
- New `audio_scene/sample_provider.rs` (355 prod) + 6 tests;
  `audio_runtime/sample_provider_tests.rs` (7 tests); audio_scene1492/1500,
  audio_runtime1468, checkpoint1488.
- Tests: gameplay 1990; editor audio_play 9; native audio_ 7; schema/count126.
- Ограничения: fixed procedural tones (no microphone/callback/streaming);
  phase fixed0; no anti-aliasing (naive square/saw, >Nyquist alias); provider
  PCM per-source derived, not charged to host imported-asset PCM budget (each
  provider ≤480000 frames); provider clips do not enter host SceneClips/
  import_recipes maps (synthesized directly; checkpoint restore self-contained).

## Проверка

- Temp: gameplay 1990, editor audio_play 9, native audio_ 7; fmt/clippy/wasm/
  depgraph OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8354 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
