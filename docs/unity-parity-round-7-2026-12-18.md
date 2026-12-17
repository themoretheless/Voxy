# Unity parity, раунд 7: prewarm/скорость частиц, priority voice stealing, spatial nav queries

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-6-2026-12-17.md](unity-parity-round-6-2026-12-17.md).
Новых MCP-схем нет (каталог остался 102).

## Частицы: prewarm и simulation_speed

- `ParticleEmitter3D.prewarm: bool` (serde default false, skip at default).
  Требует конечный ненулевой `duration` и `start_delay + duration <= 10 с`;
  иначе descriptor отклоняется `valid()`/`build`/`sync`/`set_emitter`.
  Prewarm прогоняет полный цикл (`start_delay + duration`) фиксированным
  шагом 1/64 с (до 640 шагов, последний шаг округляется вверх к границе
  цикла) через обычный путь симуляции: включая start_delay, bursts,
  initial_burst, sub-emitters, modules, curves и trails. Запускается один
  раз на активацию (`build`, `spawn`, `sync` нового/реактивированного
  эмиттера, `clear`); на обычных тиках и повторном sync не повторяется.
  Реактивация со старыми частицами дожигает их prewarm-проходом. `clear`
  продолжает RNG-поток. `simulation_speed == 0` пропускает prewarm без
  отложенного запуска.
- `ParticleEmitter3D.simulation_speed: f32` (0..=16, default 1, skip at
  default). Масштабирует эффективный dt только эмиттера: lifecycle clock,
  rate/bursts, start_delay/duration, возраст/lifetime частиц, gravity/damping/
  modules/curves/trails и скорость эмиттера для InheritVelocity (делится на
  effective dt). Живые частицы используют текущую скорость своего эмиттера.
  0 замораживает всё это и подавляет непрерывную/timed/distance-эмиссию;
  явные `initial_burst` и `burst()` всё ещё спавнят частицы с age 0.
  `rate_over_distance` остаётся на мировую дистанцию и подавляется при 0.
  Prewarm скорость не укорачивает; legacy speed 1.0 арифметически прежний.
- Константы на `ParticleEmitter3D`: `MAX_SIMULATION_SPEED=16`,
  `PREWARM_STEP_SECONDS=1/64`, `MAX_PREWARM_SECONDS=10`, `MAX_PREWARM_STEPS=640`.
- 103 particle-теста (15 новых).

Ограничения: prewarm >10 с отклоняется, не обрезается; тоггл prewarm через
`set_emitter`/обычный sync не ретроактивен; глобального simulation speed
нет (только per-emitter и существующий set_paused).

## Аудио: priority-based voice stealing

- `SceneAudioRuntime::synchronize` теперь выполняет одновременный admission
  по кандидатам (живые voices + новые/сменившие playback identity/ожидающие
  источники), а не последовательный старт. Ранг: audible раньше paused;
  priority по возрастанию (0 — важнее), затем newest admission order.
  Берётся до capacity, остальные — **deferred** с повтором на каждом sync.
- Если все голоса заняты higher-priority источниками, новый lower-priority
  отклоняется в deferred; higher-priority voice никогда не вытесняется.
  Равный priority вытесняет самый старый (smallest monotonic admission
  order), новый источник считается новее; deferred сохраняет старый order
  (нет thrash при повторном sync).
- Paused/inactive/spatial-without-listener источники ранжируются после
  audible и освобождают место вне зависимости от priority. Stopped/
  завершённые one-shot не занимают seat (завершение определяется по
  mixer liveness до admission). Один shot с reverb tail может быть украден
  в хвосте.
- Steal cleanup: `Mixer::stop` жертвы, очистка voice mapping/`source_voice_id`,
  установка deferred до старта замены; контролы после steal целятся в новый
  voice id. Явный `stop_source` очищает deferral (не перезапускается).
  Изменение priority/освобождение мест на следующем sync переоценивает
  очередь; улучшенный priority может вернуть источник. Checkpoint получил
  optional `admission_order`, `deferred`, `voice_evictions` (legacy без них
  байт-совместим; restore выводит legacy order из voice serials). Новые
  getters: `is_source_playing`, `source_has_voice`, `source_voice_id`,
  `deferred_sources`, `voice_capacity`, `voice_evictions`; `Mixer::paused`.
- Под capacity legacy allocation order и output бит-идентичны. 164
  audio-теста gameplay (12 новых), 106 `voxy_audio`.

Ограничения: решение о stealing только на `synchronize` (локальные
управляющие вызовы до следующего sync не перебалансируют). Извлечение
(`extract_scene_audio`) по-прежнему ограничивает число authored-источников
переданным max_sources; runtime принимает over-capacity snapshot, но для
сцен с большим числом источников вызывающий хост должен передать больший
лимит extraction (иначе snapshot отклоняется ещё до synchronize).
Stealed/deferred теряют cursor/filter/voice state и начинают с range start.

## Навигация: spatial query API

Новый публичный модуль `voxy_navigation::query` (типы также ре-экспортируются
из `voxy_gameplay::navigation` / `voxy_gameplay`), 0 новых компонентов/схем:

- Типы: `NavSample { position, normal, distance }`,
  `NavRaycastHit { hit, point, normal, distance }`,
  `NavClosestEdge { point, normal, distance }`,
  `NavPathStatus { Complete, Partial, Invalid }`,
  `NavPathQuery { status, waypoints, expanded }`,
  `GridPathQuery { status, cells, expanded }`,
  `MAX_NAV_QUERY_EXPANSIONS=4096`.
- `SceneNavigationGrid`: `sample_position(point, max_distance)`, `raycast(from,to)`,
  `find_closest_edge(point,max_distance)`, `path_status(start,goal,max_expanded)`,
  `path_status_cells(start,goal,max_expanded)`.
- `SceneNavMesh`: те же `sample_position`, `raycast`, `find_closest_edge`,
  `path_status` + `_filtered` варианты с area_filter allow-list.
- Core (`voxy_navigation`): `HeightfieldNavGrid::{step_between,path_status}`,
  `NavMesh::{sample_position,raycast,find_closest_edge,path_status,
  path_status_with_costs}` (+ optional allowed mask).
- Семантика: grid sample — ближайший центр walkable-клетки (3D расстояния,
  row-major tie-break, normal +Y); grid raycast — XZ DDA с теми же step/slope
  правилами, что find_path_3d, возвращает первую границу; obstacle/off-grid
  start → hit at from; find_closest_edge — граница walkable-региона.
  Grid path_status: Complete/Partial (лучшая достижимая клетка)/Invalid,
  budget capped 4096. Mesh sample — ближайшая точка на allowed полигоне
  (inside projection или граница); mesh raycast — покрытие отрезка
  полигонами (tolerance 1e-3), без off-mesh links; closest edge — ребро без
  соседа; path_status — Complete/Partial/Invalid (+ obstacle endpoint,
  bounds, cost/mask semantics). 32 новых теста (16 core + 16 gameplay);
  `voxy_navigation` 35, gameplay navigation 101.

Ограничения: grid sample дискретен по центрам клеток; grid raycast — XZ
footprint и не проверяет Y конца; mesh raycast геометрический по покрытию
полигонов (не portal graph, ignores links); geometric mesh queries не
отклоняют точки внутри obstacle volume (это делают только path_status
endpoints); O(n) сканы без spatial acceleration; max_expanded ≤4096.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1141 passed, 0 failed.
- `cargo test -p voxy_editor --lib mcp::schemas::tests` — 8 passed (102 схемы).
- `cargo test -p voxy_audio --lib` — 106 passed; `voxy_navigation` — 35.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7159 passed, 0 failed,
  432 ignored**. Audio-модули разбиты под line budget:
  `audio_runtime/introspection.rs`, `audio_runtime_checkpoint/validation.rs`.
