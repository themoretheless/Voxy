# ENG-07 · Звук: Doppler в portable Play, воксельная окклюзия, pinna, кэш и браузерный E2E

Закрыты остатки ENG-07 по звуку: portable/offline Play теперь использует тот же
акустический Doppler, что редактор, нативный плеер и web; воксельная окклюзия
`trace_voxel_occlusion_gain` подключена к извлечению звука сцены; расхождение
`audio`/`rms` в `tools/qualify_desktop.py` устранено и закрыто явной проверкой.
Дополнительно (раунд 27): front/back + elevation pinna расширен узкополосным
спектральным notch и elevation-зависимыми ITD/ILD (с checkpoint-состоянием и
legacy-bypass), внешний `voxy_world::World` подключён к реальному host-у —
браузерному voxel-terrain демо (`index.html?voxel=1`) с listener'ом по
персонажу, пространственными источниками, bounded cache и status-binding;
движущийся звук и terrain-звук проверены браузерным E2E на Chrome Canary и Edge
в WebGPU и WebGL.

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

Для повторяющихся извлечений добавлен bounded external-world кэш:
`ExternalVoxelOcclusionCache` + `extract_scene_audio_with_voxel_world_cached(
scene, max_sources, world, world_revision, &mut cache)`. Ключ — точные
`(listener_bits, source_bits)`, значение — DDA-gain (≤
`VOXEL_OCCLUSION_MAX_STEPS = 32` шагов на сегмент). Host передаёт монотонный
`world_revision`; при его смене кэш очищается (`invalidations`) и следующий
extraction пересчитывает DDA, при неизменных позициях/ревизии — `reuses`.
Ёмкость `EXTERNAL_VOXEL_CACHE_ENTRIES = 8` (FIFO, `evictions`); статистика
`ExternalVoxelCacheStats { builds, reuses, evictions, invalidations, entries,
revision }`. Полного snapshot террейна не копируется: стоимость на ревизию —
≤ `32 × active_spatial_sources` ленивых sample'ов (для terrain-host 3
источника → ≤ 96), между ревизиями — O(1) попадания по ключу. Host обязан
бампать ревизию на любом изменении мира (редактирование блоков/взрыв,
вода/стриминг residency, замена мира); иначе возможен stale gain.

### Production-host: браузерное voxel-terrain демо

Реальный host с внешним `voxy_world::World` и аудио теперь есть —
[`crates/voxy_web/src/browser/audio.rs`](../../crates/voxy_web/src/browser/audio.rs)
(`WebEngine` владеет 27-чанковым `BootstrapScene.world` в режиме
`web/index.html?voxel=1`). Host:

- строит синтетическую сцену `SceneGraph` с `AudioListener` и тремя
  `AudioSource` (asset `terrain-tone`, 48 кГц mono 440 Гц loop, загружается
  через `load_scene_clips` из встроенного WAV): `clear-above` (+10 м по Y,
  gain 0.5), `occluded-below` (−3 м по Y, gain 0.8) и `rear-right-above`
  (+4/+4/+6 м, gain 0.3);
- переводит локальные координаты персонажа в мировые
  (`world = local*16 + [16,10,16]`, точная инверсия
  `voxel_character_position()`), ставит listener в центр персонажа и
  следует за ним; источники двигаются вместе с listener'ом;
- каждый фиксированный 1/60 с тик вызывает
  `extract_scene_audio_with_voxel_world_cached(..., world, revision, &mut cache)`
  → `SceneAudioRuntime::synchronize_at` → `render`; PCM забирается
  `take_voxel_audio()` и отправляется в `game-sound.mjs` из `index.html`;
- бампает `voxel_audio_revision` на загрузке нового мира, `destroy_voxel_center`,
  `pour_voxel_water`, `start_water_boundary_demo` и `poll_voxel_water`;
  `load_voxel_scene` сбрасывает runtime/cache;
- отдаёт wasm-bindings `voxel_audio_step()`, `take_voxel_audio()`,
  `voxel_audio_status()` (JSON: steps/frames/rms/peak, listener local/world,
  worldRevision, cache-статистика, по каждому role — `occlusionGain`
  combined, `staticGain`, `voxelGain`, `lowpassHz`, `pinnaCutoffHz`,
  `pinnaNotchDepth`, `pinnaElevationItd`, `pinnaElevationIld`, `itd`,
  `headShadow`, `pitch`, `time`).

В `web/index.html` добавлена кнопка `#sound` (AudioContext включается только по
жесту), отдельный `audioTime`-аккумулятор (звук идёт фиксированными 1/60 с
шагами независимо от GPU-контактов персонажа), а listener/источники
обновляются текущей позицией персонажа. `window.voxyDemo.audioStatus()`
используется E2E. `project_game/sound.rs` и `project_game.rs` не менялись в
этой части (только аддитивные поля pinna в `Sound::status`).

Terrain E2E (`web/tests/terrain-audio.mjs` + `tools/test_web_terrain_audio.py`,
Chrome Canary и Edge, WebGPU+WebGL) даёт:

| Наблюдение | WebGPU (Chrome/Edge) | WebGL (Chrome/Edge) |
|---|---|---|
| settled: clear-above occlusion/static/voxel | `1.0 / 1.0 / 1.0` | `1.0 / 1.0 / 1.0` |
| settled: occluded-below occlusion/static/voxel | `0.015849 / 1.0 / 0.015849` | `0.015849 / 1.0 / 0.015849` |
| settled: rear-right-above occlusion | `1.0` | `1.0` |
| pinna: clear-above / occluded-below / rear | cutoff `11000 / 6500 / 9085.9 Гц`; ITD `+120 / −120 / +311.1 µs`; rear notch `0.655`, ILD `+0.728 дБ` | то же |
| settled → idle: cache builds / reuses | `204 → 204`; reuses `582 → 642` (Chrome) / `579 → 639` (Edge) | `201 → 201`; reuses `189 → 249` |
| moved (D): builds / listener local x | `204 → 216`; x `+0.0208` | `201 → 213`; x `+0.0208` |
| destroy (`#destroy`, 91 блок): revision / invalidations / builds | `rev 1 → 3`, `invalidations 8`; builds `→ 222` (Chrome) / `→ 219` (Edge); entries `6/3` | `rev 1 → 2`, `invalidations 8`; builds `→ 219`; entries `6` |
| destroy: occluded-below gain | `0.015849 → 1.0` | `0.015849 → 1.0` |
| audio steps / captured frames / peak / rms | Chrome `363 × 800 = 290400`, peak `0.37925`, rms `0.18034`; Edge `297 × 800 = 237600`, rms `0.19089` | `158 × 800 = 126400`, peak `0.37925`, rms `0.18745` |

`staticGain = 1.0` на всех фазах (в синтетической сцене нет scene-static
коллайдеров), поэтому `occlusionGain = min(static, voxel)` доказывает, что
окклюзия приходит именно из внешнего `World`; после взрыва `occluded-below`
теряет часть твёрдых вокселей на вертикальном отрезке и gain растёт.
`clear-above` и `rear-right-above` остаются `1.0`. Кэш переиспользуется в
idle-кадрах без новых build'ов, а движение/редактирование мира корректно
инвалидирует его. WebGPU-вариант дополнительно прогоняет воду (`poll` после
взрыва), поэтому revision увеличивается на 2 (`1 → 3`), а WebGL — на 1
(`1 → 2`); это учтено проверками (`edited.revision > moved.revision`,
invalidations/builds). В WebGL `#destroy` также может очистить путь полностью
или оставить 1 воксель — в текущем прогоне gain `1.0` на всех четырёх
браузерах/бэкендах.

Отчёты: [terrain Chrome Canary](audio/browser-e2e/terrain-chrome-canary/report.json),
[terrain Edge](audio/browser-e2e/terrain-edge/report.json); состояния и логи —
в `audio/browser-e2e/terrain-{chrome-canary,edge}/{webgpu,webgl}/`.
Terrain E2E, как и project-audio E2E, выполнялся на приватной dev-сборке
`/tmp/audio_pkg` из текущего дерева (`wasm-bindgen-cli 0.2.127`); SHA-256
зафиксирован в `report.json`, финальная пересборка `web/pkg` — за lead.

Измерения:

| Проверка | Результат |
|---|---|
| `reference-voxel-destruction` (native host) | combined `0.12589253`, static-only `0.25`, voxel expected `0.12589253` (DDA: 1 твёрдый воксель, static: 2 поверхности) |
| editor portable Play, стена `[2,0,2]` | combined `0.12589253` при static `0.5`; restore сохраняет cutoff, следующий sync восстанавливает combined |
| runtime, muffle/амплитуда | cutoff `604.28 Гц` для gain `0.1259`; отношение steady-state выходов voxel/clear равно occlusion gain; деактивация ячейки возвращает `1.0` без restart |
| кэш authored-вокселей | неизменная сцена: `builds` не растёт, `reuses` растёт; деактивация/активация/вставка/удаление ячейки меняет ключ; 5 разных сцен → `entries = 4`, `evictions ≥ 1` |
| внешний адаптер | `voxel_world_occlusion_gain` на `SceneVoxels::world()` = `0.12589253` (1 твёрдый воксель), совпадает с `extract_scene_audio_with_voxel_world` |
| external-world кэш | неизменные позиции/ревизия: `builds` не растёт, `reuses` растёт; смена ревизии/мира: `invalidations`, пересчёт gain; >8 сегментов → `entries=8`, `evictions ≥ 2` |
| terrain-host | реальный `World` 27 чанков: clear/static=voxel=1; below static=1, voxel `0.015849`; после `#destroy` gain `0.015849→1.0` (WebGPU) / `0.125893` (WebGL) |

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
- `audio_scene::tests::external_world_cache_reuses_invalidates_and_bounds_entries`
  (reuse между тиками, инвалидация по revision/замене мира, движение
  listener/source, non-spatial/inactive skip, FIFO-лимит 8);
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
HRTF-датасета: геометрический вывод `PinnaCue` в `audio_scene.rs` и
ограниченные фильтры/сдвиги в `voxy_audio` — one-pole low-pass cutoff на оба
уха, узкополосный front/back notch (4.8 кГц) на оба уха, elevation-зависимый
ITD-сдвиг и elevation-зависимый ILD (аттенюация одного уха).

### Геометрия и отображение

`AudioListenerSnapshot` теперь несёт нормализованные оси слушателя
`forward` (локальный `-Z`, как камера/glTF) и `up` (локальный `+Y`) помимо
`right`; извлечение валидирует конечность и ненулевую длину всех трёх осей.
`source_pinna_cue(listener_position, listener_right, listener_forward,
listener_up, source_position) -> Option<PinnaCue>` (а
`source_pinna_cutoff_hz` — его проекция только на cutoff):

- `dir = normalize(source - listener)`; при совпадении/расстоянии ≤ `1e-6` м,
  нефинитных или вырожденных осях → `None` (bypass);
- `rear = clamp(-dot(dir, forward), 0, 1)`; `elevation = clamp(dot(dir, up), -1, 1)`;
- `lateral = dot(dir, right)` (вырожденный/нефинитный `right` отключает только
  ILD; cutoff/ITD/notch остаются);
- отображение `voxy_audio::pinna_cutoff_hz(rear, elevation)`:
  - rear: линейно `20 kHz → 5 kHz`;
  - выше слушателя: линейно `20 kHz → 11 kHz`;
  - ниже слушателя: линейно `20 kHz → 6.5 kHz`;
  - при обеих активных составляющих берётся минимальный (сильнейший) cutoff;
  - `rear ≤ 1e-6` и `|elevation| ≤ 1e-6` → `None` — точный bypass передней
    полусферы, боковой плоскости, центра и совпадающей точки; нефинитные
    входы также `None`.
- front/back notch: `notch_depth = 0`, если `rear ≤ 1e-6`, иначе
  `rear * 0.9` (`voxy_audio::pinna_notch_depth`); центр `4.8 кГц`, `Q = 1.4`;
- elevation ITD: `elevation_itd_seconds = elevation * 120 µs`
  (`voxy_audio::pinna_elevation_itd_seconds`; выше — положительный сдвиг, ниже —
  отрицательный); добавляется к горизонтальному Woodworth ITD и клампится к
  `±MAX_INTERAURAL_DELAY_SECONDS = ±1 мс`;
- elevation ILD: `elevation_ild_db = elevation * 1.5 дБ`
  (`voxy_audio::pinna_elevation_ild_db`) при `|lateral| > 1e-6`, иначе `0`;
  положительный (выше) аттенюирует дальнее ухо, отрицательный (ниже) — ближнее;
  для front/back/center с `lateral ≈ 0` оба уха остаются сбалансированными.

Публичные константы: `PINNA_MAX_CUTOFF_HZ = 20_000`,
`PINNA_REAR_CUTOFF_HZ = 5_000`, `PINNA_ELEVATION_ABOVE_CUTOFF_HZ = 11_000`,
`PINNA_ELEVATION_BELOW_CUTOFF_HZ = 6_500`, `PINNA_BYPASS_EPSILON = 1e-6`,
`PINNA_NOTCH_CENTER_HZ = 4_800`, `PINNA_NOTCH_Q = 1.4`,
`PINNA_NOTCH_MAX_DEPTH = 0.9`, `PINNA_ELEVATION_ITD_MAX_SECONDS = 120 µs`,
`PINNA_ELEVATION_ILD_MAX_DB = 1.5`, `PINNA_LATERAL_EPSILON = 1e-6`.
`AudioSourceSnapshot` заполняет `pinna_cutoff_hz`/`pinna_notch_depth`/
`pinna_elevation_itd_seconds`/`pinna_elevation_ild_db` только для активных
пространственных источников при активном слушателе; inactive/non-spatial/
listenerless-источники получают `None`/нули. `PinnaCue` возвращается
`source_pinna_cue`, а runtime getter `source_pinna_cue(owner)` отдаёт
применённый cue.

Модель остаётся детерминированной аппроксимацией, а не измеренным HRTF:
front/back — комбинация rear-cutoff и узкополосного notch на 4.8 кГц;
elevation — cutoff + линейный ITD-сдвиг ±120 µs + ILD ±1.5 дБ (аттенюация
одного уха); нет зависимости от расстояния, вертикальных pinna-нотчей,
частотно-зависимого elevation-ILD или калибровки по субъективным зачётам.
DC gain low-pass/notch равен единице, low-frequency тракт почти не меняется.
Точный front/level/side/center/non-spatial/listenerless путь остаётся
бит-идентичным.

### DSP и жизненный цикл

`voxy_audio::PinnaFilter` — один one-pole low-pass на оба уха:
`y[n] = y[n-1] + alpha * (x[n] - y[n-1])`,
`alpha = 1 - exp(-2π * min(cutoff, 0.45 * rate) / rate)`. Фильтр применяется
после ITD и head-shadow, до gain/bus/channel и dry/wet-роутинга; оба уха
фильтруются одинаково (сигнал после ITD/head-shadow). `None` не создаёт
фильтр вовсе, поэтому front/level/center путь бит-идентичен прежнему.

`PinnaNotch` (вынесен в [`pinna_notch.rs`](../../crates/voxy_audio/src/pinna_notch.rs))
— нормализованный two-pole notch (`b0=1/a0`, `b1=−2cosω/a0`, `b2=b0`,
`a1=−2cosω/a0`, `a2=(1−α)/a0`, `ω=2π·4800/rate`, `α=sinω/(2Q)`) в
direct-form-II-transposed форме `[z1,z2]` на ухо; выход
`out = x + depth·(notch(x) − x)`. Применяется **после** cutoff-low-pass и
**до** gain/bus, одинаково к обоим ушам. `depth == 0` не создаёт фильтр
(exact bypass). `seek_seconds` сбрасывает состояние notch и cutoff;
`set_looping(true)` во время drain сохраняет состояние; one-shot голос
обрабатывает notch/cutoff во время ограниченного ITD-drain и отбрасывает
остаточное IIR-состояние при release. Нефинитное/выходящее за `1e6` состояние
сбрасывается в ноль.

Elevation ITD применяется в `SceneAudioRuntime::spatial_route`: к
горизонтальному `source_itd_seconds` добавляется
`pinna.elevation_itd_seconds`, сумма клампится к ±1 мс и передаётся в
`set_voice_itd`. Head-shadow strength по-прежнему зависит только от азимута;
far-ear сторона выбирается по знаку суммарного ITD (как и раньше). Elevation
ILD применяется к channel gains после pan/cone/occlusion: при `azimuth > 0`
(источник справа) выше-источник аттенюирует левое (far) ухо, ниже-источник —
правое (near); при `azimuth < 0` зеркально; при `azimuth == 0` ILD=0.

API `Mixer`: `set_voice_pinna(id, Option<f32>)` (конечный cutoff в
`(0, 20 kHz]`, иначе `InvalidFormat`; `None` снимает фильтр; retune сохраняет
память) и `pinna(id) -> Option<f32>`; `set_voice_pinna_notch(id, f32)` (depth
в `[0,1]`; `0` снимает notch; требует активного cutoff; retune сохраняет
состояние) и `pinna_notch(id) -> Option<f32>`. `set_voice_pinna(None)` снимает
и cutoff, и notch. `seek_seconds` сбрасывает память фильтра, сохраняя
cutoff/depth; `set_looping(true)` во время drain сохраняет память; one-shot
голос обрабатывает pinna во время ограниченного ITD-drain и отбрасывает
остаточное IIR-состояние при release (аналогично head-shadow); нефинитные
состояния сбрасываются в ноль.

### Checkpoint

`VoiceCheckpoint`/`VoiceWire` сериализуют pinna-состояние:

- baseline (round 26): опциональные `pinna_cutoff_hz` (биты `f32`) и
  `pinna_state` (`[u64; 2]` — память one-pole `f64` левого/правого уха);
  присутствуют только вместе;
- round 27 extended: `pinna_notch_depth` (биты `f32`, `(0,1]` или `Some(0)` как
  явный bypass-маркер), `pinna_notch_state` (`[u64; 4]` — `[z1,z2]` left/right),
  `pinna_elevation_itd` и `pinna_elevation_ild` (биты `f32`); в новом wire
  `elevation`-поля присутствуют всегда при активном cue (включая нули), что
  отличает extended-wire от legacy cutoff-only;
- mixer-валидация: cutoff конечный `(0, 20 kHz]`, notch depth конечный
  `0..=1`, nonzero depth требует cutoff и state, state/глубина только вместе,
  `|state| ≤ 1e6`; extended-поля требуют cutoff;
- legacy cutoff-only wire (без extended-полей) восстанавливает ровно
  cutoff/one-pole и **не** применяет notch/elevation ITD/ILD до следующего
  sync/local setter; legacy wire без cutoff вообще — точный bypass;
- runtime `valid_source_pinna` для extended-wire сверяет весь
  `PinnaCue` с сохранённой геометрией (`cutoff ±1e-2 Гц`, notch depth ±1e-5,
  elevation ITD ±1e-7 с, ILD ±1e-4 дБ); geometry-bypass/non-spatial/
  source-baseline-без-listener отклоняют extended state. `valid_source_itd`
  для extended-wire ожидает горизонтальный ITD + сохранённый elevation offset
  (с клампом ±1 мс), для legacy — только горизонтальный. Partial-wire без
  обоих baseline сохраняет legacy-acceptance;
- восстановленный runtime хранит saved cue (`source_pinna_cue`) и cutoff
  (`source_pinna_cutoff`); legacy cutoff-only отдаёт `Some(PinnaCue)` с
  нулевыми notch/elevation; повторный checkpoint сохраняет legacy-форму.

`ListenerMotion` в runtime-checkpoint дополнительно сериализует `forward` и
`up` (опционально). Legacy-wire без обоих восстанавливает world-up базис из
`right`: `forward = normalize(up × right)`, `up = normalize(right × forward)`
(для `right = [1,0,0]` это `[0,0,-1]`/`[0,1,0]`); частичное присутствие,
нулевая/нефинитная или не-единичная ось отклоняются. При обоих отсутствующих
baseline сохраняется документированное partial-wire acceptance (как у
ITD/head-shadow). Следующий sync пересчитывает cue из сцены без restart
голоса.

Проверки:

- `voxy_audio::spatial::tests::pinna_cutoff_maps_rear_elevation_and_bypass`;
- `voxy_audio::spatial::tests::pinna_notch_and_elevation_components_map_and_guard`
  (notch depth, ±ITD, ILD/lateral gating, nonfinite/clamp);
- `voxy_audio::tests::pinna_filter_attenuates_high_frequencies_both_ears_and_bypass_is_bit_exact`
  (8 кГц/200 Гц, оба уха, более низкий cutoff сильнее, exact bypass,
  валидация/stopped voice);
- `voxy_audio::tests::pinna_checkpoint_continuation_tamper_and_lifecycle_edges`
  (бит-точное продолжение, legacy strip, tamper cutoff/state, retune/seek,
  ITD-drain и looping);
- `voxy_audio::tests::pinna_notch_attenuates_center_tone_both_ears_and_validates`
  (4.8 кГц tone: depth 0.45/0.9, 200 Гц почти без потерь, оба уха, exact
  bypass, валидация depth/cutoff);
- `voxy_audio::tests::pinna_notch_checkpoint_continuation_tamper_and_lifecycle_edges`
  (continuation, legacy cutoff-only strip, tamper depth/state/cutoff, retune,
  seek, ITD-drain);
- `audio_scene::tests::pinna_cue_geometry_distinguishes_front_back_elevation_and_rotated_listener`
  (front/side/center bypass, rear/above/below, диагонали, повёрнутый слушатель,
  non-spatial/inactive/listenerless, нефинитные/вырожденные оси);
- `audio_scene::tests::pinna_cue_maps_notch_elevation_itd_ild_and_lateral_gating`
  (`PinnaCue`/snapshot: rear notch, ±elevation ITD, lateral-gated ILD,
  rear+above+right min-cutoff combination, degenerate right);
- `audio_runtime::tests::pinna_cue_front_back_elevation_spectra_and_center_bypass`
  (8 кГц: front > above > below > back; 4.8 кГц notch-ratio; 200 Гц почти без
  потерь; center/side/non-spatial/listenerless bypass);
- `audio_runtime::tests::pinna_elevation_itd_and_lateral_ild_shape_impulse_and_tone`
  (импульс: above ведёт правым ухом, below — левым; 200 Гц: ILD-асимметрия
  above/below и зеркальные стороны против level-baseline; elevation ITD
  сдвигает суммарный lateral ITD);
- `audio_runtime_checkpoint::archive_integration_tests::pinna_checkpoint_persists_state_rederives_and_rejects_geometry_tamper`
  (wire-поля, продолжение, front-перестройка без restart/сдвига cursor,
  tamper cutoff/state/geometry/legacy).
- `audio_runtime_checkpoint::archive_integration_tests::pinna_extended_elevation_checkpoint_persists_notch_itd_ild_and_tamper`
  (rear+above+right: wire notch/ITD/ILD, бит-точное продолжение, tamper,
  legacy cutoff-only restore на elevated-геометрии).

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
`pinnaCutoffHz`, `pinnaNotchDepth`, `pinnaElevationItd`, `pinnaElevationIld`,
`itd`, `headShadow`, `reverbSend`). Он не влияет на воспроизведение и
используется E2E/диагностикой.

Сцена: `CharacterBody`-слушатель в `[0,1,6]` (speed 4.0, gravity 0), передний
источник в `[0,1,0]` (gain 0.8), задний источник в `[0,1,12]` (pinna),
стена `[0,1,3]` (`BoxCollider [0.5,2,0.2]`), reverb-зона `[4,6,3]` с
центром `[0,1,6]` (`wet=0.6`). Сценарий: 30 тиков `W` (приближение к
переднему источнику, выход из reverb-зоны), затем 25 тиков `D` (обход стены,
удаление от источника).

Наблюдаемые значения (`project_game_audio_status`), идентичные на Chrome
Canary 161.0.8219.4 и Edge 159.0.4402.55 в WebGPU и WebGL:

| Фаза | listener | front Doppler | front occlusion | front lowpass | front pinna | rear pinna | reverb wet |
|---|---|---|---:|---:|---|---:|---:|
| initial | `[0,1,6]` | 1.0 | 0.5 | 2400 Гц | `null` | 5000 Гц | 0.6 |
| approach (W×30) | `[0,1,4]` | 1.01166 | 0.5 | 2400 Гц | `null` | 5000 Гц | 0 |
| clear (D×25) | `[1.667,1,4]` | 0.99551 | 1.0 | 9607.86 Гц | `null` | 5315.29 Гц | 0 |

Дополнительно: rear Doppler `0.98834` на approach и `0.99762` на clear;
захвачено 44 000 стерео-фреймов = 55 тиков × 800, фазы дали 24 000 и 20 000
фреймов с ненулевой энергией; `peak = 0.26208`, `rms = 0.102109`. Задний
источник имеет notch depth `0.9` (initial/approach) и `0.881` после
бокового смещения; elevation-ITD/ILD у level-источников равны нулю
(проверяется `test_web_audio.py`).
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
`report.json` фиксирует SHA-256 wasm/JS-пакета и фикстуры. Оба browser-E2E
(project-audio и terrain-audio) выполнены на приватной dev-сборке
`/tmp/audio_pkg` из текущего дерева (`wasm-bindgen-cli 0.2.127`,
`web/build.sh`-совместимая сборка): `voxy_web_bg.wasm` `e8ff9663e46e…`,
`voxy_web.js` `664985d45104…`; `web/pkg` в дереве не перезаписывался —
финальная пересборка остаётся за lead.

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

Повторный headless-прогон после round-27 pinna notch / elevation ITD+ILD и
external-cache (текущие debug-бинарники `voxy_editor` `a8c1b508…`,
`voxy_player` `fbca5542…`): `sky-relay` — 17 совпадающих состояний,
`river-run` — 19, `atelier` — 19, все passed; native и portable `audio_rms`
совпадают побитово: `0.01455655763082418`, `0.00542222570282843`,
`0.011079706477800672` (значения изменились относительно round-26 из-за
pinna notch/elevation, паритет сохранён). Отчёт:
[qualify-desktop-headless-after-r27.json](audio/qualify-desktop-headless-after-r27.json).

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
# browser terrain-world audio E2E (index.html?voxel=1, real 27-chunk World):
python3 tools/test_web_terrain_audio.py --pkg /tmp/audio_pkg \
  --output docs/engine-status-2026-12-12/audio/browser-e2e/terrain-chrome-canary
python3 tools/test_web_terrain_audio.py --pkg /tmp/audio_pkg --browser \
  "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" \
  --output docs/engine-status-2026-12-12/audio/browser-e2e/terrain-edge
```

## Ворота

- `cargo test --locked -p voxy_audio --lib`: 77 прошли, 0 упали (включая
  notch/elevation mapping, notch-filter/checkpoint и legacy-тесты).
- `cargo test --locked -p voxy_gameplay --lib`: 849 прошли, 0 упали, 0 ignored.
  Наши подмножества: `audio_` — 117/117, `pinna` — 6/6,
  `external_world_cache` — 1/1, `authored_voxel_snapshot_cache` — 1/1.
- `cargo test --locked -p voxy_editor --lib audio`: 49 прошли, 6 ignored;
  `portable_play::tests`: 2/2. Полный `voxy_editor --lib`: 758 прошли, 0 упали,
  61 ignored.
- `cargo test --locked -p voxy_native_player --lib`: 98 прошли, 8 ignored;
  `-p voxy_player --lib`: 28; `-p voxy_web --lib`: 9; `cargo build --locked -p
  voxy_web --target wasm32-unknown-unknown --profile dev` — успешно (приватный
  `/tmp/audio_pkg` `e8ff9663e46e…`, `wasm-bindgen-cli 0.2.127`); `web/pkg` не
  перезаписывался — финальная пересборка за lead.
- `python3 tools/test_qualify_desktop.py` — 10/10; headless
  `tools/qualify_desktop.py` — 3/3 игры (см. выше); браузерный project-audio
  E2E `tools/test_web_audio.py` — 4/4; terrain-audio E2E
  `tools/test_web_terrain_audio.py` — 4/4 (Chrome Canary и Edge ×
  WebGPU/WebGL); `node --test` для `web/tests/{game-clock,game-loader,
  game-sound,hdr-environment,device-loss,pause-lifecycle,startup-failure,
  animated-recovery}.mjs` — 13/13.
- `git diff --check` — exit 0; `cargo test --locked -p voxy_depgraph --offline`
  — все тесты прошли; `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p
  voxy_audio -p voxy_gameplay` — успешно.
- `cargo fmt --all -- --check` — exit 0.
- Clippy: `cargo clippy --locked --workspace --all-targets -- -D warnings` —
  exit 0.

## Остающиеся границы

- Windowed/capture-прогон `qualify_desktop.py --window`/`--capture` в этой задаче
  не запускался (ограничение «без main-screen GUI»); headless-режим проверяет
  replay, слоты, audio RMS и portable-перенос. Оконные пути не менялись.
- Web: `index.html?voxel=1` теперь production-host с внешним `World` и аудио
  (listener по персонажу, 3 пространственных источника, terrain-окклюзия,
  pinna, cache, status-binding). Остальные режимы `index.html` (`terrain=1`,
  `gravity=1`, `waterCheck=1`, animated) аудио не микшируют; `voxy_app`
  террейн-режим, editor MCP world-сессии и native player с внешним `World`
  по-прежнему разделены. Для них готовы `extract_scene_audio_with_voxel_world`
  / `extract_scene_audio_with_voxel_world_cached` и bounded-адаптер
  `voxel_world_occlusion_gain`; это осознанная граница, а не скрытая проводка.
- Кэш authored-вокселей ограничен `VOXEL_SNAPSHOT_CACHE_ENTRIES = 4` записями
  на поток и FIFO-вытеснением; ключ включает только `VoxelCell`-владельцев,
  поэтому изменение не-воксельных объектов сцены кэш не инвалидирует (это
  соответствует содержимому `SceneVoxels`). Ошибки сборки не кэшируются.
  Внешний кэш (`EXTERNAL_VOXEL_CACHE_ENTRIES = 8`, FIFO) хранит только
  DDA-gain по точным позициям и инвалидируется **только** при смене
  host-переданного `world_revision`; host обязан бампать ревизию на любом
  изменении мира/стриминга. DDA ограничен 32 шагами, поэтому стена дальше 32
  вокселей от слушателя не учитывается voxel-моделью (scene-static продолжает
  работать). В terrain-host стоимость/ревизию ограничивает число источников
  (3) и шагов (≤96 sample/ревизию); полного snapshot террейна нет.
- Воксельная модель считает только `CollisionShape::FullCube`; unloaded/
  unavailable ячейки и ячейки с концами отрезка не считаются твёрдыми.
- Порог `18 дБ/воксель` и `min`-комбинирование — выбранная документированная
  модель, а не калибровка по измерениям; при необходимости значения вынесены в
  публичные константы `VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL` и
  `VOXEL_OCCLUSION_MAX_STEPS`.
- Pinna — детерминированная spherical-head/pinna-аппроксимация, а не измеренный
  HRTF: one-pole cutoff на оба уха, узкополосный notch 4.8 кГц (depth ≤0.9,
  `Q=1.4`), elevation-ITD ±120 µs и elevation-ILD ±1.5 дБ (аттенюация одного
  уха при ненулевом lateral); нет зависимости от расстояния, вертикальных
  pinna-нотчей, частотно-зависимого elevation-ILD и калибровки по
  субъективным зачётам. Front/back = rear-cutoff + notch; elevation = cutoff +
  ITD + ILD; при обеих активных составляющих cutoff — минимум. Точный
  front/level/side/center/non-spatial/listenerless путь остаётся
  бит-идентичным. Checkpoint-валидация extended-cue использует допуски
  `1e-2 Гц` / `1e-5` / `1e-7 с` / `1e-4 дБ` и сохранённую геометрию baseline;
  legacy cutoff-only wire сохраняет старое поведение до следующего sync;
  partial-wire без обоих baseline сохраняет legacy-acceptance, а listener
  identity/телепорт трактуется как позиционное движение.
- Как и раньше, motion baseline в checkpoint проверяется по сохранённым данным;
  listener identity/телепорт и source remove/re-add трактуются как позиционное
  движение с клампингом.
- Браузерный E2E покрывает Chrome Canary и Edge (WebGPU+WebGL) на приватной
  dev-сборке из текущего дерева; Firefox/Safari и финальный `web/pkg` не
  проверялись в этой задаче (финальную пересборку `web/pkg` выполняет lead).
  Terrain-host слушает персонажа/источники в мировых координатах через
  синтетическую `SceneGraph`; это не полноценный игровой микшер для
  произвольных сцен/ассетов, а демонстрационный host внешнего `World`.
