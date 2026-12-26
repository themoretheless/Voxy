# Unity parity, раунд 4: lifetime-модули частиц, obstacles/cost overrides навигации, AudioReverbFilter

Дата: 17 декабря 2026 года. Продолжение
[unity-parity-round-3-2026-12-17.md](unity-parity-round-3-2026-12-17.md) по
пробелам из [unity-parity-audit-2026-12-17.md](unity-parity-audit-2026-12-17.md).

## Частицы: семь lifetime-модулей

`ParticleModule3D` (serde `type`, snake_case, `deny_unknown_fields`) получил
варианты; модули выполняются в фиксированном порядке независимо от порядка
списка (максимум 16 модулей на эмиттер):

1. **`velocity_over_lifetime`** — `linear[3]`, `orbital[3]`,
   `orbital_offset[3]`, `radial`, `speed_modifier`, `space` (`world`/`local`,
   новый `ParticleModuleSpace3D`). В Voxy это аддитивная модель: linear/radial
   — ускорения, orbital вращает смещение вокруг центра орбиты (Родригес,
   смещение добавляется до интеграции позиции), `speed_modifier^dt` масштабирует
   скорость; world/local пространство. Диапазоны: linear/radial ≤10000,
   orbital ≤1000 рад/с, offset ≤1000, modifier 0..=10.
2. **`force_over_lifetime`** — `force[3]`, `randomized`, `space`; аддитивное
   ускорение; randomized даёт детерминированное стабильное направление на
   частицу, не расходуя legacy RNG-поток.
3. Legacy `force_field`/`noise` в авторском порядке.
4. **`limit_velocity_over_lifetime`** — `limit` (0=off), `dampen` 0..=1,
   `drag` 0..=1000: drag экспоненциально гасит скорость, превышение лимита
   убирается с коэффициентом dampen; лимит изотропный.
5. **`inherit_velocity`** — `multiplier` ±10; скорость эмиттера
   `(origin_now-origin_prev)/dt` добавляется при спавне (Initial-режим Unity,
   не continuous), ограничена.
6. **`color_by_speed`** — `speed_range`, `tint_min`/`tint_max` RGBA;
   умножает color и end_color, без накопления.
7. **`size_by_speed`** — `speed_range`, `scale [min,max]` 0..=16; умножает
   size и end_size.
8. **`rotation_by_speed`** — `speed_range`, `angular_velocity [min,max]`
   ±1000 рад/с; добавляет Z-скорость вращения к импульсу при спавне.
`BySpeed` сэмплируют скорость после коллайдеров шага; после лимита скорость
ограничена `MAX_PARTICLE_SPEED=1_000_000`, non-finite → 0. Эмиттеры без новых
модулей побайтно legacy; RNG-поток сохранён. Новые константы
`ParticleModule3D::MAX_*` и тип `ParticleModuleSpace3D` экспортируются.
14 новых тестов (serde/валидация/точные эффекты/порядок/детерминизм/legacy).

Ограничения: кривых/градиентов по-прежнему нет; лимит скорости изотропный;
нет ExternalForces/Lights/CustomData; вращение билборда только Z; Inherit
Velocity только Initial; randomized — стабильное направление, не на каждый
кадр; `speed_modifier` экспоненциальный; Cost/Force порядок описан в модуле.

## Навигация: obstacle carving и per-query cost overrides

- `NavObstacleElement` (`game.nav-obstacle.v1`, тег `shape`) — box
  `half_extents[3]` или cylinder `radius`/`half_height`; центр — мировая
  трансляция узла, поворот/масштаб игнорируются; до 32 препятствий
  (`MAX_NAV_OBSTACLES`), extent ≤1000. Неактивные валидные игнорируются.
  Grid: клетка блокируется по центру XZ, если её `floor_y`-полоса
  пересекается с Y-интервалом препятствия (до инфляции радиуса); старт/цель
  внутри footprint отклоняются. Polygon navmesh: полигон исключается, если
  его центроид внутри 3D-препятствия; старт/цель внутри — `BlockedEndpoint`.
  voxy_navigation grid/polygon path builders исключают заблокированное.
- `cost_overrides: BTreeMap<String, f32>` у `NpcDestination` и
  `NpcNavMeshDestination` — per-query множители (0.1..=100) для активных
  областей `NavAreaElement`, переопределяют стоимость только этого запроса;
  неизвестная/неактивная область отклоняется (`UnknownNavArea`), диапазон —
  `AuthoredNavCostOverride`; пустое/отсутствующее поле — legacy. Grid
  cell/link и polygon destination/portal множители используют override;
  area_filter продолжает блокировать; эвристика остаётся допустимой.
- Fingerprint поднят до v4: включает активность/форму/мировую трансляцию
  препятствий и сортированные overrides; изменение → rebuild/replan,
  отклонённый refresh сохраняет состояние.
- Editor overlay/authoring: labels `/cost_overrides/*` и obstacle schema;
  preview маршрута учитывает overrides. Новые ошибки:
  `AuthoredNavCostOverride`, `AuthoredNavObstacle`.
- Тесты: voxy_navigation 19; gameplay navigation 72 (13 новых), полный
  gameplay 1027; editor navigation 10.

Ограничения: carving по центру клетки/центроиду полигона, мелкие препятствия
между центрами могут не перекрыть клетку/полигон; off-mesh links не
удаляются автоматически (явные телепорты могут пересекать препятствие);
override доступен только именованным областям (default area не
переопределяется); direct `SceneNavigationGrid::build` использует authored
стоимости, overrides действуют через планирование `NpcDestination`.

## Аудио: per-source AudioReverbFilter

- `AudioReverbFilter` (`game.audio-reverb-filter.v1`) на том же узле, что
  `AudioSource`: `dry_level`, `room`, `room_hf`, `reflections_level`,
  `reverb_level` (0..1), `decay_time` 0.1..=20 с, `decay_hf_ratio` 0.1..=2,
  `reflections_delay`/`reverb_delay` 0..=0.5 с, `diffusion` 0..1,
  `density` 0..=100, `hf_reference` 1000..=20000 Гц, `lf_reference`
  20..=1000 Гц. Default — сухой bypass (как отсутствие фильтра).
- DSP: 8 early taps + 4 comb + 2 all-pass на ухо (стерео Schroeder);
  `room` масштабирует задержки, `decay_time*decay_hf_ratio/(1+3*room_hf)` —
  RT60 верхней полосы, `density` — число активных comb/taps, `diffusion` —
  all-pass коэффициент; `lf_reference` валидируется, но нейтрален.
  Порядок: distortion → LP → HP → chorus → echo → reverb filter →
  пространственная цепочка (ITD/head-shadow/pinna) → gain/bus; speed
  ресемплится до фильтров.
- Bounded tail: max(echo,chorus)+reverb tail, cap 1<<20 frames; pause
  замораживает, seek/relocate сбрасывает, loop сохраняет; NaN/oversized
  state → silence; guard-состояние ограничено. Checkpoint: optional
  ReverbFilterCheckpoint (legacy absent → None), canonical base64 state;
  tamper/длины/индексы отклоняются. Runtime: `source_reverb_filter(owner)`,
  sync/resync/bypass/preflight; `AudioFilterSettings.reverb_filter:
  Option<AudioReverbFilterSettings>`, Mixer `set_voice_reverb_filter`/
  `voice_reverb_filter`.

Ограничения: это не проприетарный Unity DSP, а детерминированная
комб/all-pass аппроксимация; уровни — линейные 0..1 (не mB); `room_lf` и
`room_rolloff_factor` не моделируются; очень долгие decay могут обрезаться
общим tail-капом; смена room/pre-delay сбрасывает только reverb-состояние.

## Интеграция и подсчёт

Новые схемы: `game.nav-obstacle.v1` и `game.audio-reverb-filter.v1` →
MCP-каталог 93 → **95**; обновлены счётчики в `mcp/schemas.rs`,
`mcp/mod.rs`, `tools/test_voxy_mcp.py`, `tools/test_author_routes.py`,
`docs/voxy-mcp.md`. Экспортированы `NavObstacleElement`,
`MAX_NAV_OBSTACLE(S)/EXTENT`, `AudioReverbFilter`,
`ParticleModuleSpace3D`. Регистрации добавлены в
`register_routes_and_triggers` / `register_scene_presentation`.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1027 passed, 0 failed.
- `cargo test -p voxy_audio --lib` — 106 passed, 0 failed.
- `cargo test -p voxy_navigation --lib` — 19 passed.
- Editor: schemas 7 passed, navigation 10 passed.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7022 passed, 0 failed,
  432 ignored**.
