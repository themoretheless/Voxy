# ENG-07 · Звук: Doppler в portable Play, воксельная окклюзия, pinna, кэш и браузерный E2E

Закрыты остатки ENG-07 по звуку: portable/offline Play теперь использует тот же
акустический Doppler, что редактор, нативный плеер и web; воксельная окклюзия
`trace_voxel_occlusion_gain` подключена к извлечению звука сцены; расхождение
`audio`/`rms` в `tools/qualify_desktop.py` устранено и закрыто явной проверкой.
Дополнительно: front/back + elevation pinna-подход реализован в mixer/runtime/
checkpoint, authored-воксельный мир кэшируется между тиками, внешний
`voxy_world::World` получил ограниченный адаптер, а движущийся звук проверен
браузерным E2E (Doppler/окклюзия/reverb/pinna) на Chrome Canary и Edge в WebGPU
и WebGL.

## Doppler в portable Play

До исправления `Transfer::mix` в [portable_play/mod.rs](../../crates/voxy_editor/src/portable_play/mod.rs)
вызывал не-Doppler `synchronize` даже при `steps > 0`, тогда как editor Play
(`audio_play::advance`), нативный плеер (`sync_and_mix_audio`) и web
(`project_game/sound.rs`) передавали `synchronize_at` с шагом `steps / 60`.
Поэтому portable-слот сохранял другой motion baseline/Doppler и другой `rms`.

Теперь portable Play при `steps == 0` фиксирует базовую позицию через
`synchronize`, а при `steps > 0` передаёт `steps / 60` секунд в
`synchronize_at`; формула та же: позиционные скорости из дельт, скорость звука
из атмосферы сцены (`343 м/с` при 20 °C), `base_pitch × Doppler`, ограничение
`0.25..=4.0`. Checkpoint по-прежнему хранит base pitch, motion baseline и
doppler pitch, поэтому продолжение после restore бит-точно совпадает с
непрерывным воспроизведением.

Проверки:

- `portable_play::tests::portable_play_derives_doppler_curve_and_restores_checkpoint_exactly`:
  серия шагов `-0.1 м / (1/60 с)` к слушателю даёт ожидаемую кривую
  `compute_doppler_pitch_shift` (совпадает с editor/native/web), слот содержит
  `rms` и audio motion baseline; restore и продолжение совпадают по pitch/RMS, а
  итоговые portable-checkpoint байты равны.
- `runtime::tests::audio_doppler_checkpoint_continuation_matches_uninterrupted`
  (native): три шага приближения, `save_bytes`/`load_bytes`, пять шагов
  продолжения — pitch, `audio_samples`, `audio_rms`, `source_time` и итоговый
  слот совпадают.
- `audio_play::tests::play_advance_wires_elapsed_frame_dt_into_doppler` (editor):
  существующая проверка elapsed-dt остаётся зелёной.

## Воксельная окклюзия

`extract_scene_audio` в [audio_scene.rs](../../crates/voxy_gameplay/src/audio_scene.rs)
теперь после scene-static raycast-окклюзии применяет
`trace_voxel_occlusion_gain`:

- мир вокселей: authored `VoxelCell`-сцена автоматически собирается в
  `SceneVoxels` (бюджет 128 ячеек/8 чанков) при наличии активного
  пространственного источника и слушателя; явный внешний `voxy_world::World`
  можно передать через `extract_scene_audio_with_voxel_world` (он имеет
  приоритет над authored-ячейками);
- твёрдость: только загруженные (`Sample::Loaded`) блоки с
  `CollisionShape::FullCube`; unloaded/unavailable считаются пустыми;
- сегмент: Amanatides–Woo DDA, не более `VOXEL_OCCLUSION_MAX_STEPS = 32` шагов;
  ячейки, содержащие слушателя или источник, исключаются (как endpoint-коллайдеры
  в scene-static модели);
- потеря: `VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL = 18.0` дБ на твёрдый воксель
  (`10^(-18/20) ≈ 0.1259` линейно); один метровый блок сильнее одной
  scene-static поверхности (`0.5`), поэтому voxel-вклад не маскируется `min`;
- комбинирование: `occlusion_gain = min(scene_static_gain, voxel_gain)`;
  дублирование одной стены двумя моделями не перемножается; voxel-проход
  выполняется и тогда, когда scene-static запрос упал в fallback `1.0`;
- fallback: нет воксельного мира или `SceneVoxels::snapshot` не собрался
  (невалидные ячейки) → только scene-static; ошибка DDA/координат → `1.0`;
  неактивные/непространственные источники и отсутствие слушателя → `1.0`.

### Кэш authored-воксельного мира между тиками

`extract_scene_audio` больше не пересобирает `SceneVoxels` на каждом тике.
Потокобезопасный (точнее, thread-local) кэш в `audio_scene.rs` хранит до
`VOXEL_SNAPSHOT_CACHE_ENTRIES = 4` собранных миров и ключуется структурным
отпечатком всех `VoxelCell`-владельцев:

- `NodeId` владельца, биты локальных `translation`/`rotation`/`scale`,
  `active_self`, биты `BoxCollider::half_extents` (или его отсутствие);
- битовая маска запрещённых/влияющих компонентов: наличие родителя,
  `CharacterBody`, `KinematicBody`, `LiquidBody`, `AngularMotion`, `RigidBody3D`.

Поэтому неизменная сцена переиспользует собранный мир между тиками (и между
несколькими `extract_scene_audio` в одном тике), а любое редактирование
ячейки, её активация/деактивация, вставка/удаление `VoxelCell`, изменение
коллайдера или добавление запрещённого компонента меняет ключ и пересобирает
мир; посторонние трансформы сцены и движение не-воксельных объектов кэш не
инвалидируют. Ошибки сборки не кэшируются (fallback на static). Внешний
`voxy_world::World` кэш не использует: он читается лениво и ограничен
`VOXEL_OCCLUSION_MAX_STEPS = 32` DDA-шагами на источник.

Наблюдаемость: `voxel_snapshot_cache_stats() -> VoxelSnapshotCacheStats`
(`builds`, `reuses`, `evictions`, `entries`); `SceneVoxels`-сборка считается
только при успешном `snapshot`. Host-проверки подтверждают переиспользование
между тиками: editor portable Play и native player (`reference-voxel-destruction`)
после `advance`/`extract` видят рост `reuses` без роста `builds`.

### Внешний `voxy_world::World`: адаптер и границы host-путей

Публичный API `extract_scene_audio_with_voxel_world(scene, max_sources,
Some(&world))` применяет DDA ко всем активным пространственным источникам.
Для host-ов, которым нужен один сегмент, добавлен
`voxel_world_occlusion_gain(world, listener, source)` — тот же bounded-адаптер
(≤32 лениво сэмплируемых ячеек, исключение endpoint-ячеек, `18 дБ` на
`FullCube`); он проверен на реальном `voxy_world::World` из `SceneVoxels` и
совпадает с извлечением.

В репозитории по-прежнему нет production-host-а, где одновременно есть
внешний террейн-`World` и аудио-рантайм: browser `voxel_terrain`/`browser.rs`
не имеет аудио-микшера и сценовых `AudioSource`/`AudioListener`; `voxy_app`
террейн-режим звук не микширует; editor MCP world-сессии и native player
работают в разных режимах. Поэтому внешний мир подключён на уровне
извлечения/адаптера и тестов, а не искусственным host-кодом; authored
`VoxelCell`-путь (editor/native/portable/web project games) покрыт end-to-end.
Это осознанная граница, а не пропущенная проводка: при появлении host-а с
`World` + аудио ему достаточно передать `Some(&world)` в
`extract_scene_audio_with_voxel_world` или вызвать `voxel_world_occlusion_gain`.

Измерения:

| Проверка | Результат |
|---|---|
| `reference-voxel-destruction` (native host) | combined `0.12589253`, static-only `0.25`, voxel expected `0.12589253` (DDA: 1 твёрдый воксель, static: 2 поверхности) |
| editor portable Play, стена `[2,0,2]` | combined `0.12589253` при static `0.5`; restore сохраняет cutoff, следующий sync восстанавливает combined |
| runtime, muffle/амплитуда | cutoff `604.28 Гц` для gain `0.1259`; отношение steady-state выходов voxel/clear равно occlusion gain; деактивация ячейки возвращает `1.0` без restart |
| кэш authored-вокселей | неизменная сцена: `builds` не растёт, `reuses` растёт; деактивация/активация/вставка/удаление ячейки меняет ключ; 5 разных сцен → `entries = 4`, `evictions ≥ 1` |
| внешний адаптер | `voxel_world_occlusion_gain` на `SceneVoxels::world()` = `0.12589253` (1 твёрдый воксель), совпадает с `extract_scene_audio_with_voxel_world` |

Проверки:

- `audio_scene::tests::scene_voxel_cells_combine_by_min_with_static_occlusion`
  (1/2 вокселя, деактивация, `min`);
- `audio_scene::tests::explicit_voxel_world_excludes_endpoints_bounds_steps_and_takes_precedence`
  (внешний `World`, endpoint-исключение, лимит 32 шага, приоритет внешнего мира,
  ленивый пропуск);
- `audio_scene::tests::malformed_voxels_fall_back_to_static_and_inactive_sources_skip_voxels`;
- `audio_scene::tests::authored_voxel_snapshot_cache_reuses_and_invalidates_on_cell_changes`
  (переиспользование, инвалидация по активации/вставке/удалению, разные
  `NodeId`, лимит 4 записи и eviction, сброс при удалении компонента);
- `audio_runtime::tests::voxel_occlusion_applies_muffle_and_rederives_without_restart`;
- `audio_runtime_checkpoint::tests::voxel_occlusion_checkpoint_preserves_cutoff_and_rederives_combined_gain`;
- native `runtime::tests::audio_voxel_occlusion_host_wiring_uses_scene_voxel_world`;
- editor `portable_play::tests::portable_play_applies_scene_voxel_occlusion_and_restores_cutoff`;
- в native/portable host-тестах дополнительно проверяется рост `reuses` без
  роста `builds` между тиками.

Host-пути: editor Play, editor portable Play, native player и web project game
вызывают `extract_scene_audio`, поэтому authored `VoxelCell`-сцены (включая
`reference-voxel-destruction`) получают voxel-окклюзию без отдельного
host-кода. Web `project_game/sound.rs` использует тот же fixed-step Doppler и
извлечение; браузерный moving-audio E2E (`project-audio.mjs`/`test_web_audio.py`,
Chrome Canary + Edge WebGPU/WebGL) проверяет Doppler, окклюзию, reverb и pinna.

## Pinna: front/back и elevation

Добавлен детерминированный front/back + elevation cue, не требующий
HRTF-датасета. Он состоит из геометрического вывода cutoff в
`audio_scene.rs` и одного ограниченного one-pole low-pass на оба уха в
`voxy_audio`.

### Геометрия и отображение

`AudioListenerSnapshot` теперь несёт нормализованные оси слушателя
`forward` (локальный `-Z`, как камера/glTF) и `up` (локальный `+Y`) помимо
`right`; извлечение валидирует конечность и ненулевую длину всех трёх осей.
`source_pinna_cutoff_hz(listener_position, listener_forward, listener_up,
source_position)`:

- `dir = normalize(source - listener)`; при совпадении/расстоянии ≤ `1e-6` м,
  нефинитных или вырожденных осях → `None` (bypass);
- `rear = clamp(-dot(dir, forward), 0, 1)`; `elevation = clamp(dot(dir, up), -1, 1)`;
- отображение `voxy_audio::pinna_cutoff_hz(rear, elevation)`:
  - rear: линейно `20 kHz → 5 kHz`;
  - выше слушателя: линейно `20 kHz → 11 kHz`;
  - ниже слушателя: линейно `20 kHz → 6.5 kHz`;
  - при обеих активных составляющих берётся минимальный (сильнейший) cutoff;
  - `rear ≤ 1e-6` и `|elevation| ≤ 1e-6` → `None` — точный bypass передней
    полусферы, боковой плоскости, центра и совпадающей точки; нефинитные
    входы также `None`.

Публичные константы: `PINNA_MAX_CUTOFF_HZ = 20_000`,
`PINNA_REAR_CUTOFF_HZ = 5_000`, `PINNA_ELEVATION_ABOVE_CUTOFF_HZ = 11_000`,
`PINNA_ELEVATION_BELOW_CUTOFF_HZ = 6_500`, `PINNA_BYPASS_EPSILON = 1e-6`.
`AudioSourceSnapshot.pinna_cutoff_hz` заполняется только для активных
пространственных источников при активном слушателе; inactive/non-spatial/
listenerless-источники получают `None`.

Это не измеренный HRTF-датасет и не pinna-нотч: модель меняет только
высокочастотный спектр (rear/above/below), оставляя DC gain равным единице,
а ITD/ILD/head-shadow и low-frequency тракт — без изменений. Дополнительно
нет вертикального ITD/нотчей и зависимости от расстояния; cutoff — гладкая
детерминированная аппроксимация, а не калибровка по субъективным зачётам.

### DSP и жизненный цикл

`voxy_audio::PinnaFilter` — один one-pole low-pass на оба уха:
`y[n] = y[n-1] + alpha * (x[n] - y[n-1])`,
`alpha = 1 - exp(-2π * min(cutoff, 0.45 * rate) / rate)`. Фильтр применяется
после ITD и head-shadow, до gain/bus/channel и dry/wet-роутинга; оба уха
фильтруются одинаково (сигнал после ITD/head-shadow). `None` не создаёт
фильтр вовсе, поэтому front/level/center путь бит-идентичен прежнему.

API `Mixer`: `set_voice_pinna(id, Option<f32>)` (конечный cutoff в
`(0, 20 kHz]`, иначе `InvalidFormat`; `None` снимает фильтр; retune сохраняет
память) и `pinna(id) -> Option<f32>`. `seek_seconds` сбрасывает память
фильтра, сохраняя cutoff; `set_looping(true)` во время drain сохраняет
память; one-shot голос обрабатывает pinna во время ограниченного ITD-drain и
отбрасывает остаточное IIR-состояние при release (аналогично head-shadow);
нефинитные состояния сбрасываются в ноль.

### Checkpoint

`VoiceCheckpoint`/`VoiceWire` получили опциональные `pinna_cutoff_hz` (биты
`f32`) и `pinna_state` (`[u64; 2]` — память `f64` левого/правого уха). Они
присутствуют только вместе; legacy-wire без обоих восстанавливает точный
bypass. Валидация mixer: cutoff конечный, `0 < cutoff ≤ 20 kHz`, память
конечная и `|y| ≤ 1e6`; `Some` без пары или пара без cutoff отклоняются.

`ListenerMotion` в runtime-checkpoint дополнительно сериализует `forward` и
`up` (опционально). Legacy-wire без обоих восстанавливает world-up базис из
`right`: `forward = normalize(up × right)`, `up = normalize(right × forward)`
(для `right = [1,0,0]` это `[0,0,-1]`/`[0,1,0]`); частичное присутствие,
нулевая/нефинитная или не-единичная ось отклоняются. Runtime проверяет
сохранённый nonzero cutoff против сохранённой геометрии baseline
(`|cutoff - expected| ≤ 1e-2 Гц`): non-spatial, geometry-bypass,
несовпадающий cutoff и source-baseline-без-listener отклоняются; при обоих
отсутствующих baseline сохраняется документированное partial-wire acceptance
(как у ITD/head-shadow). Восстановленный runtime до следующего `synchronize`
сохраняет saved cutoff/память и отдаёт его через
`source_pinna_cutoff(owner)`; следующий sync пересчитывает cue из сцены без
restart голоса.

Проверки:

- `voxy_audio::spatial::tests::pinna_cutoff_maps_rear_elevation_and_bypass`;
- `voxy_audio::tests::pinna_filter_attenuates_high_frequencies_both_ears_and_bypass_is_bit_exact`
  (8 кГц/200 Гц, оба уха, более низкий cutoff сильнее, exact bypass,
  валидация/stopped voice);
- `voxy_audio::tests::pinna_checkpoint_continuation_tamper_and_lifecycle_edges`
  (бит-точное продолжение, legacy strip, tamper cutoff/state, retune/seek,
  ITD-drain и looping);
- `audio_scene::tests::pinna_cue_geometry_distinguishes_front_back_elevation_and_rotated_listener`
  (front/side/center bypass, rear/above/below, диагонали, повёрнутый слушатель,
  non-spatial/inactive/listenerless, нефинитные/вырожденные оси);
- `audio_runtime::tests::pinna_cue_front_back_elevation_spectra_and_center_bypass`
  (8 кГц: front > above > below > back; 200 Гц почти без потерь; center/side/
  non-spatial/listenerless bypass);
- `audio_runtime_checkpoint::archive_integration_tests::pinna_checkpoint_persists_state_rederives_and_rejects_geometry_tamper`
  (wire-поля, продолжение, front-перестройка без restart/сдвига cursor,
  tamper cutoff/state/geometry/legacy).

## Браузерный E2E движущегося звука

Добавлены новые файлы (существующие web-тесты и `project_model-parts` не
менялись):

- `docs/engine-status-2026-12-12/audio/make_fixture.py` — детерминированная
  генерация проекта `browser-audio-project` (WAV 48 кГц/440 Гц, `assets.json`,
  `main.scene.json`, `project.voxy`) и сборка `browser-audio.vpak`
  (`target/debug/voxy_editor --build-project`);
- `web/tests/project-audio.mjs` — гоняет реальный `web/game.html`, жмёт
  `#sound`, шлёт DOM-клавиши `KeyW`/`KeyD`, снимает `project_game_audio_status()`
  и проверяет захваченный PCM (`AudioBufferSourceNode.start`);
- `tools/test_web_audio.py` — headless-раннер (Chrome Canary/Edge, WebGPU и
  WebGL), сервер, валидация состояний и отчёт `report.json`.

Для наблюдаемости добавлен wasm-binding `project_game_audio_status()`:
`Sound::status` отдаёт JSON с `rms`/`peak`/`samples`, выбранной reverb-зоной
(`reverb`, `reverbWet`), `listenerPosition` и массивом `sources`
(`position`, `dopplerPitch`/`pitch`/`basePitch`, `occlusionGain`, `lowpassHz`,
`pinnaCutoffHz`, `itd`, `headShadow`, `reverbSend`). Он не влияет на
воспроизведение и используется E2E/диагностикой.

Сцена: `CharacterBody`-слушатель в `[0,1,6]` (speed 4.0, gravity 0), передний
источник в `[0,1,0]` (gain 0.8), задний источник в `[0,1,12]` (pinna),
стена `[0,1,3]` (`BoxCollider [0.5,2,0.2]`), reverb-зона `[4,6,3]` с
центром `[0,1,6]` (`wet=0.6`). Сценарий: 30 тиков `W` (приближение к
переднему источнику, выход из reverb-зоны), затем 25 тиков `D` (обход стены,
удаление от источника).

Наблюдаемые значения (`project_game_audio_status`), идентичные на Chrome
Canary 161.0.8219.4 и Edge (Chromium 161) в WebGPU и WebGL:

| Фаза | listener | front Doppler | front occlusion | front lowpass | front pinna | rear pinna | reverb wet |
|---|---|---|---:|---:|---|---:|---:|
| initial | `[0,1,6]` | 1.0 | 0.5 | 2400 Гц | `null` | 5000 Гц | 0.6 |
| approach (W×30) | `[0,1,4]` | 1.01166 | 0.5 | 2400 Гц | `null` | 5000 Гц | 0 |
| clear (D×25) | `[1.667,1,4]` | 0.99551 | 1.0 | 9607.86 Гц | `null` | 5315.29 Гц | 0 |

Дополнительно: rear Doppler `0.98834` на approach и `0.99762` на clear;
захвачено 44 000 стерео-фреймов = 55 тиков × 800, фазы дали 24 000 и 20 000
фреймов с ненулевой энергией; `peak = 0.26286`, `rms = 0.102315`.
Это подтверждает: Doppler растёт при приближении и падает при удалении,
окклюзия спадает с 0.5 до 1.0 после обхода стены без restart голоса, reverb
wet падает с 0.6 до 0 при выходе из зоны, а pinna остаётся bypass для
переднего источника и активной для заднего (cutoff меняется с 5000 на
5315.29 Гц при боковом смещении).

Отчёты и логи: [Chrome Canary WebGPU](audio/browser-e2e/chrome-canary/webgpu/test.log),
[Chrome Canary WebGL](audio/browser-e2e/chrome-canary/webgl/test.log),
[Edge WebGPU](audio/browser-e2e/edge/webgpu/test.log),
[Edge WebGL](audio/browser-e2e/edge/webgl/test.log);
сводные `report.json` лежат в `audio/browser-e2e/{chrome-canary,edge}/`.
`report.json` фиксирует SHA-256 wasm-пакета и фикстуры; E2E перегенерирован на финальной пересборке `web/pkg` (`voxy_web_bg.wasm`
`74ecaa82…`, 44 349 439 B; `voxy_web.js` `0a3c3d86…`), собранной с
`wasm-bindgen-cli 0.2.127` (см. `web/build.sh`); отчёты фиксируют этот wasm
hash.

## `qualify_desktop.py`: Doppler vs portable audio RMS

До исправления headless-прогон на debug-бинарниках падал на `sky-relay` и
`river-run`:

```
sky-relay: checkpoint differs: uninterrupted.slot vs copied-editor.slot: ['audio', 'rms']
river-run: checkpoint differs: uninterrupted.slot vs copied-editor.slot: ['audio', 'rms']
atelier: passed, 19 matching states
```

`atelier` проходил, потому что в нём listener/source не движутся. Причина —
non-Doppler portable Play (см. выше), а не эталон или ожидания сценария.
Исправлен код portable Play; в [qualify_desktop.py](../../tools/qualify_desktop.py)
добавлена явная проверка `verify_audio_rms` (native `audioRms` против сохранённого
`rms` в portable-слоте, `rel_tol=1e-9`, `abs_tol=1e-12`) и запись измерения в
`report["projects"][name]["audio_rms"]`. Регрессия проверки —
`tools/test_qualify_desktop.py::FrameBudget::test_portable_audio_rms_must_match_native_doppler_report`.

Headless-прогон после исправления (`python3 tools/qualify_desktop.py --bin-dir
target/debug --output ...`, без `--window`/`--capture`):

| Игра | Наблюдений | native `audioRms` | portable `rms` | Итог |
|---|---:|---:|---:|---|
| sky-relay | 17 | 0.014611812859401573 | 0.014611812859401573 | passed |
| river-run | 19 | 0.005664913844137786 | 0.005664913844137786 | passed |
| atelier | 19 | 0.01110430639706394 | 0.01110430639706394 | passed |

Отчёты: [до](audio/qualify-desktop-headless-before.json) и
[после](audio/qualify-desktop-headless-after.json). Серия «после» — debug-бинарники
`target/debug/voxy_player` (`8fa02228…`) и `voxy_editor` (`e77567da…`);
серия «до» — бинарники до исправления (`d6a99ece…` / `ca0ef45e…`).

Повторный headless-прогон после pinna- и кэш-изменений (текущие debug-бинарники
`voxy_editor` `fc80314e…`, `voxy_player` `aeffd1f1…`): `sky-relay` — 17
совпадающих состояний, `river-run` — 19, `atelier` — 19, все passed; native и
portable `audio_rms` совпадают побитово:
`0.014607685290725201`, `0.005529954335236301`, `0.01108405918273987`.
Отчёт: [qualify-desktop-headless-after-pinna.json](audio/qualify-desktop-headless-after-pinna.json).

## Повторение

```sh
cargo test --locked -p voxy_audio -p voxy_gameplay --lib
cargo test --locked -p voxy_editor --lib portable_play::tests
cargo test --locked -p voxy_editor --lib audio
cargo test --locked -p voxy_native_player --lib
python3 tools/test_qualify_desktop.py
cargo build --locked -p voxy_app --bin voxy_player -p voxy_editor --bin voxy_editor
python3 tools/qualify_desktop.py --bin-dir target/debug --output out/desktop-audio
# browser moving-audio E2E (private dev pkg; replace with web/pkg after lead rebuild):
python3 docs/engine-status-2026-12-12/audio/make_fixture.py
target/debug/voxy_editor --build-project \
  docs/engine-status-2026-12-12/audio/browser-audio-project \
  docs/engine-status-2026-12-12/audio/browser-audio.vpak
python3 tools/test_web_audio.py --pkg /tmp/audio_pkg \
  --output docs/engine-status-2026-12-12/audio/browser-e2e/chrome-canary
python3 tools/test_web_audio.py --pkg /tmp/audio_pkg --browser \
  "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" \
  --output docs/engine-status-2026-12-12/audio/browser-e2e/edge
```

## Ворота

- `cargo test --locked -p voxy_audio --lib`: 74 прошли, 0 упали (включая новые
  pinna mapping/filter/checkpoint-тесты).
- `cargo test --locked -p voxy_gameplay --lib`: 844 прошли, 0 упали, 0 ignored.
  Наши подмножества: `audio_` — 113/113, `pinna` — 3/3,
  `authored_voxel_snapshot_cache` — 1/1, `audio_scene::tests` — 32/32.
- `cargo test --locked -p voxy_editor --lib audio`: 49 прошли, 6 ignored;
  `portable_play::tests`: 2/2. Полный `voxy_editor --lib`: 753 прошли, 0 упали,
  61 ignored.
- `cargo test --locked -p voxy_native_player --lib`: 97 прошли, 6 ignored;
  `-p voxy_player --lib`: 7; `-p voxy_web --lib`: 9; `cargo build --locked -p
  voxy_web --target wasm32-unknown-unknown --profile dev` — успешно (приватный
  `/tmp/audio_pkg`, `wasm-bindgen-cli 0.2.127`).
- `python3 tools/test_qualify_desktop.py` — 10/10; headless
  `tools/qualify_desktop.py` — 3/3 игры (см. выше); браузерный E2E
  `tools/test_web_audio.py` — 4/4 (Chrome Canary и Edge × WebGPU/WebGL).
- `git diff --check` — exit 0; `cargo test --locked -p voxy_depgraph --offline`
  — все тесты прошли; `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p
  voxy_audio -p voxy_gameplay` — успешно.
- `cargo fmt --all -- --check` — exit 0.
- Clippy: `cargo clippy --locked --workspace --all-targets -- -D warnings` —
  exit 0 (после параллельных physics-фиксов); `--lib --tests` также exit 0.

## Остающиеся границы

- Windowed/capture-прогон `qualify_desktop.py --window`/`--capture` в этой задаче
  не запускался (ограничение «без main-screen GUI»); headless-режим проверяет
  replay, слоты, audio RMS и portable-перенос. Оконные пути не менялись.
- Web: браузерный `voxel_terrain`/`browser.rs` по-прежнему не имеет
  аудио-рантайма, поэтому воксельная окклюзия слышна в web project games (сцена
  с `VoxelCell`), но не в отдельном демо-режиме воксельного террейна. Внешний
  `voxy_world::World` подключён через `extract_scene_audio_with_voxel_world` и
  bounded-адаптер `voxel_world_occlusion_gain` (тесты на реальном `World`), но
  production-host-а, где одновременно есть внешний террейн-мир и аудио, в
  репозитории нет (`voxy_app` террейн-режим звук не микширует, editor MCP
  world-сессии и native player разделены). Это документированная граница, а не
  скрытая проводка.
- Кэш authored-вокселей ограничен `VOXEL_SNAPSHOT_CACHE_ENTRIES = 4` записями
  на поток и FIFO-вытеснением; ключ включает только `VoxelCell`-владельцев,
  поэтому изменение не-воксельных объектов сцены кэш не инвалидирует (это
  соответствует содержимому `SceneVoxels`). Ошибки сборки не кэшируются.
  Внешний `World` читается лениво; DDA ограничен 32 шагами, поэтому стена
  дальше 32 вокселей от слушателя не учитывается voxel-моделью (scene-static
  продолжает работать).
- Воксельная модель считает только `CollisionShape::FullCube`; unloaded/
  unavailable ячейки и ячейки с концами отрезка не считаются твёрдыми.
- Порог `18 дБ/воксель` и `min`-комбинирование — выбранная документированная
  модель, а не калибровка по измерениям; при необходимости значения вынесены в
  публичные константы `VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL` и
  `VOXEL_OCCLUSION_MAX_STEPS`.
- Pinna — детерминированная spherical-head/pinna-аппроксимация, а не измеренный
  HRTF: один one-pole low-pass на оба уха, без pinna-нотчей, без вертикального
  ITD и без изменения ITD/ILD/head-shadow; front/back кодируется rear-cutoff,
  elevation — наклоном above/below с минимумом при обеих активных
  составляющих; точный front/level/side/center/non-spatial/listenerless путь
  остаётся бит-идентичным. Checkpoint-валидация cutoff использует допуск
  `1e-2 Гц` и сохранённую геометрию baseline; partial-wire без обоих baseline
  сохраняет legacy-acceptance, а listener identity/телепорт трактуется как
  позиционное движение.
- Как и раньше, motion baseline в checkpoint проверяется по сохранённым данным;
  listener identity/телепорт и source remove/re-add трактуются как позиционное
  движение с клампингом.
- Браузерный E2E покрывает Chrome Canary и Edge (WebGPU+WebGL) на приватной
  dev-сборке из текущего дерева; Firefox/Safari и финальный `web/pkg` не
  проверялись в этой задаче (финальную пересборку `web/pkg` выполняет lead).
