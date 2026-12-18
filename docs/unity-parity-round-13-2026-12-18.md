# Unity parity, раунд 13: web particles, AudioSource time/timeSamples, NavAgent Play polish

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-12-2026-12-18.md](unity-parity-round-12-2026-12-18.md).
MCP-каталог остаётся **109** (новых authored-схем нет).

## Web: симуляция и рендер частиц

- `Dynamics` (voxy_web) теперь владеет `ParticleSystem`: build(&graph, 4096)
  при загрузке/смене сцены, sync+step на каждом fixed tick в общем порядке
  (после scene streaming, до decals); ошибки пробрасываются JsValue; reload
  пересобирает систему; device recovery сохраняет её. В `project_registry`
  зарегистрированы `game.particle-emitter-3d.v1` и
  `game.particle-external-force.v1` (раньше particle-сцены не загружались).
- `project_game/particle_cpu.rs`: host-testable billboard projection (та же
  математика, что native/editor: view_projection, cull w<=0/outside NDC,
  size/color lerp + fade, min size 0.5, rotation, far→near sort). Web не имеет
  split-view; billboard'ы рисуются через существующий UI overlay quad pipeline
  (`upload_ui_quads`, `Display::append` после HUD перед UI images/text,
  overlay: true), camera projection берётся до opaque-depth fit.
- Untextured web particles работают; textured emitters пока рисуются tinted
  untextured quad'ами (white fallback), trails/mesh renderer/UV cache — TODO.
  Empty/culled/no-camera scenes не делают upload.
- 8 новых web host-тестов (17 passed), wasm check/build + была ad-hoc Chrome
  E2E (WebGL/WebGPU: 40×40 оранжевый billboard в центре, исчезновение после
  lifetime, depth painting near-over-far, decal regression). `Cargo.toml`
  получил dev-dependencies для host tests; Cargo.lock не менялся.

## Аудио: AudioSource time/timeSamples seek

- Runtime API `SceneAudioRuntime`:
  `source_time(owner) -> Option<f64>` (был f32),
  `source_time_samples(owner) -> Option<u64>`,
  `set_source_time(owner, f64)`, `seek_source` alias,
  `set_source_time_samples(owner, u64)`, `seek_source_samples` alias.
  `sample_rate()`, `source_clip_frames()`, `source_pending_seek_samples()`.
- Семантика: absolute clip time (не AudioRange-relative), seconds округляются
  к ближайшему sample frame, `set_source_time(source_time())` sample-idempotent;
  clamp в playable bounds `[range.start, range.end-1]` / `[0, clip_frames-1]`;
  past-end → last playable frame (loop wraps на следующем advance, one-shot
  releases). Negative/NaN/Inf → ошибка; unknown owner → Ok(false).
- Живой voice (playing или paused) — cursor сдвигается на месте, VoiceId и
  все настройки сохраняются, filter/ITD/head-shadow/pinna history
  сбрасывается, tails отменяются. Без живого voice (deferred, stopped,
  completed, stale) target хранится как pending sample и применяется при
  следующем старте; stop_source очищает pending; resync переносит pending.
  `Mixer::seek_frame(VoiceId,u64)`, `Mixer::voice_cursor(VoiceId)`.
- Checkpoint: optional `sources[].pending_seek_frame: Option<u64>` (omit when
  absent; legacy bytes идентичны); restore валидирует pending только без voice
  и frame < clip frames (container: selected variant), missing clip rejected.
- 8 новых тестов (audio 207, voxy_audio 110, gameplay 1296 в temp).
  Ограничения: owner должен уже существовать в runtime state (после
  synchronize); нет authored time/timeSamples инспектора; нет pre-first-sync
  запоминания; restored voice-less source без pending имеет clip_frames=0 до
  следующего start.

## NavAgent Play polish

- `auto_repath=false` теперь действительно замораживает маршрут:
  `NavigationRuntime::rebuild` сохраняет существующий destination-matching
  route байт-в-байт при env-only изменениях (boxes, obstacles, voxels, links,
  areas, bounds), initial route creation и destination/settings/area-filter
  edits работают; `from_scene` сохраняет frozen routes. `auto_repath` включён
  в NavigationFingerprint (v5), toggle→true включает обычный replan.
  Diagnostics: `NavigationRefresh.frozen_routes`,
  `NavigationRuntimeStatus.frozen_routes`, `PlayNavigationDiagnostics.frozen_routes`
  (`frozenRoutes` JSON), profiler row, MCP tool description.
- Staged follower completion теперь виден: `NavigationFollower::{route_completed,
  cursor, remaining_route_distance, restore_checkpoint_state}`,
  `PlayNavigation::follower_progress(owner) -> PlayFollowerProgress`;
  `commit_follower_tick` пишет accepted RouteCursor в существующий
  controller navigation slot, поэтому `CharacterPhysics::npc_route_completed`
  работает и для agent followers; replan очищает stale completed cursor;
  env-gated window smoke учитывает stopping_distance.
- Checkpoint/portable: `NavigationFollowerCheckpoint {owner, cursor,
  current_speed bits, current_velocity bits}` в `voxy_player::desktop::save`;
  optional `navigation_followers` в PlaySessionCheckpoint и portable Slot
  (legacy bytes unchanged, skip empty), validate ≤MAX_NAV_AGENTS, unique,
  finite bounds; restore после adopt, exact tick-for-tick continuation.
- Tests: navigation 119 (+6), gameplay 1295, editor lib 785, play_mode
  navigation 12, play_session checkpoint 14, game_host_tests 31, portable
  restore tick-exact, player/native checkpoint tests.
- Ограничения: auto_repath=false замораживает route, не мир (grid/fingerprint
  всё ещё rebuild, следует столкновение/остановка — intended); freeze живёт в
  `NavigationRuntime::refresh`, не в `rebind_route`; env-gated window smoke не
  запускался; diagnostics не добавлены в serialized live-status schema.

## Проверка

- web: `cargo test -p voxy_web --lib` — 17 passed; wasm check/build OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7360 passed, 0 failed,
  433 ignored**.
