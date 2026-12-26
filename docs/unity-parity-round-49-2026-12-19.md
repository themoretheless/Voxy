# Unity parity, раунд 49: AudioMixer sidechain ducking

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-48-2026-12-19.md](unity-parity-round-48-2026-12-19.md).
MCP-каталог 123 → **124** схемы (`game.audio-mixer-duck.v1`).

## AudioMixerDuckElement

- Новый serde-компонент `AudioMixerDuckElement` (`game.audio-mixer-duck.v1`,
  deny_unknown_fields): `name` (unique, ≤ name limit), `source_group`,
  `target_group` (existing active и distinct AudioMixerGroup), `amount` 0..=1
  default0.5, `attack_seconds`/`release_seconds` 0..=5 defaults 0.1/0.3,
  `enabled` default true. Structural validation всех descriptors (вкл. inactive/
  disabled); source/target должны быть active groups даже для inactive; ≤64
  ducks (`AUDIO_MIXER_MAX_DUCKS`). Exports `AudioMixerDuckElement`,
  `AudioMixerDuckSnapshot`, `SceneAudioSnapshot::mixer_ducks`,
  `AUDIO_MIXER_MAX_DUCK_SECONDS=5.0`.
- Activity: evaluated once per `synchronize` из post-sync voice state: source
  counts if live mixer voice (admitted, not deferred/stopped/completed/stale),
  not paused by sync gate (explicit pause/active=false/spatial-without-listener),
  not authored mute, и mixer_group == source_group или любой descendant. Gain0
  counts; listener.pause (render gate) не влияет. No feedback loop.
- Envelope: normalized linear level 0..1 per duck: active +dt/attack toward1,
  inactive −dt/release toward0, clamp; zero durations snap. dt = finite positive
  elapsed from synchronize_at/published; non-elapsed/invalid → 0; first sync
  level0. factor = 1 − amount*level.
- Composition: effective_gain = (snapshot override ?? authored gain) * runtime
  group trim * product(duck factors targeting group), затем chain product к
  root. Factor в target group effective gain → target и descendants attenuated;
  source group/ancestors untouched. Multiple ducks на target multiply; amount0
  transparent, amount1 →0.
- Runtime getters: `mixer_duck_names()`, `mixer_duck_factor(name)`,
  `mixer_duck_active(name)`, `mixer_duck_level(name)`,
  `mixer_duck_group_factor(group)`, `mixer_duck_source_group(name)`,
  `mixer_duck_target_group(name)`, `mixer_duck_amount(name)` (None для unknown/
  pre-sync).
- Checkpoint: optional `mixer_runtime.ducks[]` (name, source/target groups,
  amount/attack/release/level f32 bits, active bool), emitted when active duck
  exists even without overrides; omitted by skip_serializing_if → legacy/duck-
  free wire byte-identical. Restore rebuilds/validates duck states, recomputes
  chain gains incl ducks, existing source mixer_gain consistency rejects
  tampering; delta-time envelope (no timestamp) mid-attack resumes bit-exactly.
- New `audio_runtime/ducking.rs` (270) + `ducking_tests.rs` (7 tests); изменены
  audio_scene/mixer.rs, audio_scene.rs, audio_runtime.rs, mixer_controls.rs,
  introspection.rs, audio_runtime_checkpoint.rs, checkpoint/mixer_runtime.rs,
  lib.rs (register/export), schemas.rs/mcp mod count 124, tools/docs counts.
  audio_scene.rs 1494/1500 (6 lines headroom), audio_runtime.rs 1448.
- Tests: ducking 7 (envelope, activity, amount0/1 + multi-duck, hierarchy,
  snapshot/runtime composition, checkpoint/tamper, legacy exact); mixer 8
  (serde/bounds/validation/snapshot tamper); gameplay 1956, editor 878,
  audio_ 323.
- Ограничения: нет runtime enable/override setter (меняй scene enabled/
  activity и sync); activity сэмплируется только на sync (no sub-sync
  stepping); source group descendant target sees attenuation via chain product
  (hierarchy overlap documented); amount/attack/release changes apply to carried
  level directly; activity only changes on sync.

## Проверка

- Temp: gameplay 1956, editor 878, audio_ 323; fmt/clippy/wasm/depgraph OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8316 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
