# ENG-07 · Звук: Doppler в portable Play, воксельная окклюзия и паритет RMS

Закрыты остатки ENG-07 по звуку: portable/offline Play теперь использует тот же
акустический Doppler, что редактор, нативный плеер и web; воксельная окклюзия
`trace_voxel_occlusion_gain` подключена к извлечению звука сцены; расхождение
`audio`/`rms` в `tools/qualify_desktop.py` устранено и закрыто явной проверкой.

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

Измерения:

| Проверка | Результат |
|---|---|
| `reference-voxel-destruction` (native host) | combined `0.12589253`, static-only `0.25`, voxel expected `0.12589253` (DDA: 1 твёрдый воксель, static: 2 поверхности) |
| editor portable Play, стена `[2,0,2]` | combined `0.12589253` при static `0.5`; restore сохраняет cutoff, следующий sync восстанавливает combined |
| runtime, muffle/амплитуда | cutoff `604.28 Гц` для gain `0.1259`; отношение steady-state выходов voxel/clear равно occlusion gain; деактивация ячейки возвращает `1.0` без restart |

Проверки:

- `audio_scene::tests::scene_voxel_cells_combine_by_min_with_static_occlusion`
  (1/2 вокселя, деактивация, `min`);
- `audio_scene::tests::explicit_voxel_world_excludes_endpoints_bounds_steps_and_takes_precedence`
  (внешний `World`, endpoint-исключение, лимит 32 шага, приоритет внешнего мира,
  ленивый пропуск);
- `audio_scene::tests::malformed_voxels_fall_back_to_static_and_inactive_sources_skip_voxels`;
- `audio_runtime::tests::voxel_occlusion_applies_muffle_and_rederives_without_restart`;
- `audio_runtime_checkpoint::tests::voxel_occlusion_checkpoint_preserves_cutoff_and_rederives_combined_gain`;
- native `runtime::tests::audio_voxel_occlusion_host_wiring_uses_scene_voxel_world`;
- editor `portable_play::tests::portable_play_applies_scene_voxel_occlusion_and_restores_cutoff`.

Host-пути: editor Play, editor portable Play, native player и web project game
вызывают `extract_scene_audio`, поэтому authored `VoxelCell`-сцены (включая
`reference-voxel-destruction`) получают voxel-окклюзию без отдельного
host-кода. Web `project_game/sound.rs` использует тот же fixed-step Doppler и
извлечение; отдельного браузерного E2E для движущегося звука нет.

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

## Повторение

```sh
cargo test --locked -p voxy_audio -p voxy_gameplay --lib
cargo test --locked -p voxy_editor --lib portable_play::tests
cargo test --locked -p voxy_editor --lib audio
cargo test --locked -p voxy_native_player --lib
python3 tools/test_qualify_desktop.py
cargo build --locked -p voxy_app --bin voxy_player -p voxy_editor --bin voxy_editor
python3 tools/qualify_desktop.py --bin-dir target/debug --output out/desktop-audio
```

## Ворота

- `cargo test --locked -p voxy_audio -p voxy_gameplay --lib`: 71 + 837 прошли,
  0 упали (включая новые voxel/Doppler-тесты).
- `cargo test --locked -p voxy_editor --lib audio`: 49 прошли, 6 ignored;
  `portable_play::tests`: 2 прошли. Полный `voxy_editor --lib`: 749 прошли,
  0 упали (счётчик MCP-схем в `mcp/mod.rs` обновлён до 76; аудио/Play-тесты зелёные).
- `cargo test --locked -p voxy_native_player --lib`: 96 прошли, 6 ignored;
  `-p voxy_player --lib`: 7; `-p voxy_web --lib`: 9; `cargo check -p voxy_web
  --target wasm32-unknown-unknown` — успешно; `python3 tools/test_qualify_desktop.py`
  — 10/10.
- `cargo clippy --locked --workspace --all-targets -- -D warnings` — exit 0;
  `cargo fmt --all -- --check` — exit 0; `git diff --check` — exit 0;
  `cargo test --locked -p voxy_depgraph --offline` — все тесты прошли.

## Остающиеся границы

- Windowed/capture-прогон `qualify_desktop.py --window`/`--capture` в этой задаче
  не запускался (ограничение «без main-screen GUI»); headless-режим проверяет
  replay, слоты, audio RMS и portable-перенос. Оконные пути не менялись.
- Web: браузерный `voxel_terrain`/`browser.rs` не имеет аудио-рантайма, поэтому
  воксельная окклюзия слышна в web project games (сцена с `VoxelCell`), но не в
  отдельном демо-режиме воксельного террейна. Явный API для внешнего
  `voxy_world::World` готов, но в репозитории нет host-пути, где одновременно
  есть внешний террейн-мир и аудио; `voxy_app` террейн-режим звук не микширует.
- `SceneVoxels::snapshot` пересобирается при каждом извлечении для сцен с
  `VoxelCell` (ограничено 128 ячейками/8 чанками); кэширования между тиками нет.
  DDA ограничен 32 шагами, поэтому стена дальше 32 вокселей от слушателя не
  учитывается voxel-моделью (scene-static продолжает работать).
- Воксельная модель считает только `CollisionShape::FullCube`; unloaded/
  unavailable ячейки и ячейки с концами отрезка не считаются твёрдыми.
- Порог `18 дБ/воксель` и `min`-комбинирование — выбранная документированная
  модель, а не калибровка по измерениям; при необходимости значения вынесены в
  публичные константы `VOXEL_OCCLUSION_DB_PER_SOLID_VOXEL` и
  `VOXEL_OCCLUSION_MAX_STEPS`.
- Как и раньше, motion baseline в checkpoint проверяется по сохранённым данным;
  listener identity/телепорт и source remove/re-add трактуются как позиционное
  движение с клампингом. Web host по-прежнему без отдельного движущегося
  аудио-E2E.
