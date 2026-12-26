# Unity parity, раунд 23: UiScroll inertia, AudioSource reverb mix/bypass и listener velocity mode

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-22-2026-12-18.md](unity-parity-round-22-2026-12-18.md).
MCP-каталог остаётся **113** (новых authored-схем нет).

## UI: UiScroll inertia / deceleration

- `UiScroll` новые serde-default поля: `inertia: bool` default false (opt-in),
  `deceleration_rate: f32` 0..=1 default 0.135; default поля skip → legacy JSON
  exact; `Default`/validation; `UI_SCROLL_DEFAULT_DECELERATION_RATE`.
- Runtime `SceneUiRuntime::advance_scroll_inertia(&mut self, scene, dt) ->
  Result<bool, GameplayError>` (bool = offset changed). Drag velocity
  сэмплируется из actual applied offset delta / dt, Unity-style
  `Lerp(v, Δ/dt, dt*10)` (clamp blend 1). Release (`pointer_release`) и pointer
  cancel запускают coast при инерции и axis ≥0.5 px/s. Per tick:
  `v *= deceleration_rate.powf(dt)` (decay до move), axis <0.5 px/s → 0,
  `offset += v*dt`, existing clamp_scroll; clamp axis zeroes velocity.
  rate=0 стопает сразу; rate=1 не затухает и останавливается на bounds;
  non-finite/non-positive dt — no-op.
- Новый input отменяет inertia/pending velocity: pointer press, wheel,
  scrollbar begin/track/drag, keyboard/page scroll, `scroll_owner`,
  `set_scroll_owner`, pinch. Wheel/programmatic/scrollbar/keyboard не сеют
  velocity; только drag motion. `cancel()` после release очищает coast;
  mid-drag cancel = release.
- Velocity/coast runtime-transient, не checkpointed (restore стартует без coast).
- Host wiring: native `StandaloneRuntime::advance` вызывает
  `advance_scroll_inertia` до refresh; editor `GameUiInput::update_hover`
  (live Play tick, dt hover clock) и `advance_replay` (deterministic dt), refresh_live_hover/
  play_mode pass &mut scene; web `Display::update` advances inertia с тем же
  browser-clock dt перед refresh и encode re-resolves fog volume.
- Schema `game.ui-scroll.v1` summary/sample (inertia true, decel 0.5); count 113.
  11 новых тестов: legacy no-inertia exact, coast+decay, bounds clamp, decel
  extremes, input cancellation, pointer cancel/invalid dt/repeated advance,
  checkpoint transient, editor live-tick & native tick tests. gameplay 1548,
  editor 814, native 134.
- Ограничения: web пока не имеет drag-scroll/wheel UI dispatch (inertia wiring
  dormant); `update_hover` signature сохранён, host calls explicit; velocity
  sampled per tick (flick between ticks uses prior sample); dt not clamped
  inside advance; no snapping/elastic/wheel momentum.

## Аудио: reverb_zone_mix, bypass flags, AudioListener.velocity_update_mode

- `AudioSource.reverb_zone_mix: f32` default1 (0..=1): effective send =
  `if bypass_reverb_zones || bypass_listener_effects {0} else {clamp(reverb_send *
  reverb_zone_mix,0,1)}`; `AudioSource::effective_reverb_send()`.
  `reverb_send` — Voxy extension, умножается на mix. Nonfinite defensively 0.
- `bypass_reverb_zones: bool` default false: effective send 0, dry/расстояние/
  cone/occlusion/spatial/filters/listener pause/volume unaffected; shared
  reverb tail already generated не очищается (как reverb_send=0).
- `bypass_listener_effects: bool` default false: Voxy listener-level umbrella —
  listener pause gate + listener master volume + shared reverb wet; = ignore_
  listener_pause + ignore_listener_volume + bypass_reverb_zones; НЕ bypass
  source filter chain (`bypass`), spatial cues/ITD/head-shadow/pinna/air
  absorption, bus/mixer/mute. Existing `bypass` = source filter-chain bypass
  (clears per-voice filters incl reverb filter, leaves spatial/routing/send);
  serde alias `bypass_effects`, serialization `bypass`; flags compose.
- `AudioListener.velocity_update_mode: AudioVelocityUpdateMode` (same enum
  auto|fixed_update|dynamic_update, aliases fixed/dynamic; default auto skip);
  metadata-only; AudioListenerSnapshot/checkpoint listener_motion wire;
  `listener_velocity_update_mode` getter/setter. Unknown enum rejects.
- Snapshot: `AudioSourceSnapshot.effective_reverb_send` (preflight validated
  against descriptor), `AudioListenerSnapshot.velocity_update_mode`; runtime
  applies effective send; checkpoint validates saved voice send against
  descriptor.effective_reverb_send() (zone mix/bypass bit-exact across
  checkpoint). Legacy JSON/checkpoint bytes exact.
- API: `audio_source::{effective_reverb_send, ignores_listener_pause,
  ignores_listener_volume}`; runtime getters/setters: `source_reverb_zone_mix`,
  `source_effective_reverb_send`, `source_bypass_reverb_zones`,
  `source_bypass_listener_effects`, `listener_velocity_update_mode`,
  `set_*`. Summaries `game.audio-source.v1` / `game.audio-listener.v1`.
- 8 новых тестов + 2 voxy_audio? (existing 112): mix 0/0.5/1, setters/ramps/
  send setter lockstep, bypass dry/filters/pause parity, listener umbrella,
  listener-mode metadata+setter/sync, checkpoint roundtrip/legacy/tamper. gameplay
  1549, editor 812, voxy_audio 112.
- Ограничения: bypass_listener_effects scope Voxy-defined; reverb_zone_mix
  clamped 0..1 (не Unity 0..1.1) для shared post-mix send; нет AudioReverbZone
  preset/roomHF; velocity_update_mode metadata only (Doppler unchanged); raw
  `source_reverb_send` остаётся raw, effective — новый getter; shared reverb
  tail не очищается.

## Проверка

- Temp: gameplay 1548/1549, editor 814, native 134.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7703 passed, 0 failed,
  433 ignored**. UiScroll вынесен в `ui_scene/scroll.rs`, web project_game
  ужат до 1500; восстановлены корректные версии round23 audio/web/native
  файлов после интеграции через index-blob.
