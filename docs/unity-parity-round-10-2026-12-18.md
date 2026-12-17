# Unity parity, раунд 10: ExternalForces, LifetimeByEmitterSpeed, AudioRandomContainer, Video events

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-9-2026-12-18.md](unity-parity-round-9-2026-12-18.md).
MCP-каталог 106 → **108** схем.

## Частицы: ExternalForces и LifetimeByEmitterSpeed

- Новый компонент `ParticleExternalForceElement` (`game.particle-external-force.v1`):
  `shape: ParticleFieldShape3D`, `offset [f32;3]=0`, `force [f32;3]±10000`,
  `enabled=true`. Объём мировой, axis-aligned: центр = мировая трансляция узла
  + world-axis offset; поворот/масштаб узла игнорируются; сила не вращается и
  не масштабируется. До 32 активных enabled volumes (`MAX_EXTERNAL_FORCE_VOLUMES`);
  неактинные/выключенные игнорируются, невалидные отклоняются
  `validate_particle_external_forces` (общий validation + build/sync).
- `ParticleModule3D::ExternalForces { multiplier: f32 0..=100 default1 }`: при
  наличии модуля и объёмов на шаге собирает активные объёмы в порядке
  NodeId, суммирует `force` попавших частиц (strict containment до интеграции),
  затем `velocity += sum * multiplier * dt` до LimitVelocity стадии. Несколько
  модулей складываются в authored order. В prewarm объёмы участвуют (кроме
  scene-less `clear()`).
- `ParticleModule3D::LifetimeByEmitterSpeed { speed_range:[f32;2] 0..=10000,
  lifetime_multiplier:[f32;2] 0..=16 }`: при спавне измеренная скорость
  эмиттера (bounded origin-delta/effective dt, как InheritVelocity) линейно
  отображается на speed_range (clamp; degenerate min==max → 1 если speed≥max),
  множитель применяется к spawn lifetime; несколько модулей перемножаются;
  итог clamp 0.01..=960 с. Живые частицы не меняются; prewarm `speed=0`.
- Schema sample `game.particle-emitter-3d.v1`: добавлены оба модуля (итого 16
  из 16); новый schema-entry для `game.particle-external-force.v1`.
  166 particle-тестов (21 новый).

Ограничения: объёмы axis-aligned без rotation/scale, без turbulence/falloff/
influence_mask; ExternalForces применяется ко всем эмиттерам с модулем;
speed_range >1000 недостижим из-за bounded emitter speed; lifetime clamp
0.01..960.

## Аудио: AudioRandomContainer

- `AudioRandomContainerElement` (`game.audio-random-container.v1`) на
  same-owner `AudioSource`: `assets` 1..=32 уникальных валидных asset key
  (≤1024 байт), `playback_mode: random (default) | sequential`,
  `avoid_repeating=false`, `start_index=0`, `seed=0`. Authoring validation
  отклоняет orphan/malformed/duplicate; container заменяет authored asset при
  выборе.
- `AudioSourceSnapshot` получил `playback_assets` (всегда эффективный список:
  варианты контейнера или `[descriptor.asset]` для legacy) и
  `random_container`. `import_recipes()` включает все варианты; native/web
  loaders уже декодируют import_recipes. Editor `audio_play` observations,
  portable capture и package prefab recipe scan обновлены, чтобы учитывать
  все playback_assets.
- Runtime: выбор только на старте воспроизведения или loop wrap. Sequential
  идёт `(prev+1)%len` от start_index; Random — deterministic SplitMix64,
  seeded от seed + snapshot ordinal + FNV asset-list hash (не legacy RNG),
  `avoid_repeating` тянет из остальных len-1; len1 допустим. Loop wrap:
  после кадра заворота `set_voice_clip` на следующий вариант (курсор/дробная
  фаза нового варианта, filter/spatial state сохраняются, same voice id);
  один выходной кадр может выбрать только один следующий вариант.
  Изменение assets/seed/runtime revision перезапускает; playback_mode/
  avoid_repeating/start_index применяются при следующем выборе без restart.
  `AudioRange` preflight проверяет длительности всех вариантов.
- API `source_current_asset(owner)` / alias `source_asset(owner)`. Checkpoint
  optional container wire (`assets, playback_mode, avoid_repeating,
  start_index, seed, selected, rng`), legacy JSON без поля; tamper/missing
  variant отклоняются. `voxy_audio::Mixer::{voice_loop_wraps,
  set_voice_clip}`; `Voice.loop_wraps` counter; legacy output bit-identical.
- 9 новых runtime/checkpoint-тестов, `voxy_audio` 109 (+3), gameplay audio
  195, всего gameplay 1260.

Ограничения: `AudioLocalizedClip` локализует только descriptor.asset (варианты
— verbatim); Random/Sequential без shuffle; один кадр — один wrap-step;
one-shot container остаётся consumed; новый выбор только на новом старте или
wrap; seeded stream сбрасывается при remove/readd.

## Video: event log и getters

- `MAX_VIDEO_EVENTS=64`; `VideoEventKind { Played, Paused, Stopped, Seeked,
  FrameReady, Looped, Completed }`; `VideoPlayerEvent { owner, kind, frame,
  time }` (runtime-only без serde).
- API `SceneVideoRuntime::{event, events, drain_events, clear_events}`,
  getters `status(owner) -> Option<VideoPlaybackStatus>`, `is_playing(owner)`,
  `is_paused(owner)`, `elapsed(owner)`, `playback_speed(owner)`.
- Semantics: edge-triggered; no-op вызовы silent; discovery не эмитит; step
  идёт в NodeId порядке: один `FrameReady` (если финальный отображаемый кадр
  изменился) затем максимум один `Looped` или `Completed`; manual events
  добавляются в порядке вызова; cap 64 oldest-dropped; removed owners события
  сбрасываются на следующем sync/step; `restore` очищает log; checkpoint не
  сериализует события; новые getters/`VideoEventKind`/`VideoPlayerEvent`/
  `MAX_VIDEO_EVENTS` экспортированы.
- 33 video-теста (9 новых), UI 326 passed.

Ограничения: log без callbacks/host wiring; не сохраняется в checkpoint;
FrameReady только step-driven (manual seek/stop/play эмитит свой kind);
`wait_for_first_frame`/`skip_on_drop`/`aspect_ratio` не добавлены (нет
декодера/подготовленного состояния/размеров источника).

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1260 passed, 0 failed.
- `cargo test -p voxy_audio --lib` — 109 passed.
- `cargo test -p voxy_editor --lib mcp::schemas::tests` — 7 passed (108 схем);
  editor audio_play/portable_play-тесты и web wasm проверены в финальном
  чистом прогоне.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7281 passed, 0 failed,
  432 ignored**.
