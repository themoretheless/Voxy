# Unity parity: частицы, аудиофильтры и области навигации

Дата: 17 декабря 2026 года. Основание — установленный Unity 6000.7.0f1 и
разбор его модулей через REA (`UnityEngine.ParticleSystemModule`,
`UnityEngine.AudioModule`, `UnityEngine.AIModule` и др.). В этом раунде
добавлены три группы возможностей, которых у Voxy не было.

## Частицы: вращение, шум и суб-эмиттеры

- `Particle3D` получил `rotation` (радианы) и `angular_velocity`.
  У `ParticleEmitter3D` появились `name: Option<String>`,
  `rotation_min/max`, `angular_velocity_min/max` и `sub_emitters`;
  serde-defaults сохраняют старые сцены и прежнюю последовательность RNG,
  если диапазоны вращения нулевые. Вращение интегрируется по `dt` и
  заворачивается в `[-π, π)`.
- `ParticleModule3D::Noise { strength, frequency, scroll, seed, octaves }` —
  детерминированный пространственный value-noise в локальном пространстве
  эмиттера (с поворотом в мир), ограниченная сила `<= |strength|`, жёсткий
  bypass при нулевой силе; занимает слот из лимита 16 модулей.
- `ParticleSubEmitter3D { target, on_birth, on_death, count, max_depth,
  inherit_velocity }` — дочерние эмиттеры по уникальному `name` активного
  эмиттера. Спавн на рождение и/или смерть родителя, наследование скорости,
  ограничение глубины `max_depth` 1..=8 (циклы и self-target безопасны),
  общая ёмкость системы ограничивает все спавны. Отсутствующая цель,
  дублирующиеся активные имена и некорректные правила отклоняются.
- Вращаемые билборды рисуются в нативном плеере (`UiQuad`/`upload_ui_quads`)
  и редакторе; при нулевом вращении сохраняется прежняя геометрия.
  Web-хост по-прежнему не рисует частицы.

Ограничения: шум статичен во времени (`scroll` — фиксированный локальный
сдвиг), суб-эмиттеры срабатывают только на birth/death (без collision),
смерть обрабатывается после интеграции шага, `clear()` не запускает
death-правила.

## Аудиофильтры источников

Новые компоненты на владельце `AudioSource`:

| Схема | Поля | Смысл |
| --- | --- | --- |
| `game.audio-lowpass.v1` | `cutoff_hz` 10..20000, `resonance` Q 1..5 | биквад low-pass |
| `game.audio-highpass.v1` | `cutoff_hz` 10..20000, `resonance` Q 1..5 | биквад high-pass |
| `game.audio-distortion.v1` | `distortion_level` 0..1 | нормализованный tanh-клиппер |
| `game.audio-echo.v1` | `delay_ms` 10..1000, `decay_ratio` 0..0.99, `wet_mix`, `dry_mix` 0..1 | feedback-эхо с ограниченным хвостом |
| `game.audio-chorus.v1` | `delay_ms` 5..100, `rate_hz` 0..20, `depth`, `wet_mix`, `dry_mix`, `spread_degrees` 0..180 | модулированная задержка chorus |

- Порядок обработки голоса: **distortion → low-pass → high-pass → chorus
  → echo** → существующая пространственная цепочка (air absorption/occlusion
  low-pass, ITD, head-shadow, pinna, pinna-notch) → gain/bus/reverb-send.
  Фильтры применяются и к spatial, и к non-spatial источникам.
- Микшер получил `set_voice_filters`/`voice_filters`; параметры и состояние
  фильтров входят в checkpoint опциональными полями, старые checkpoint-файлы
  восстанавливают точный bypass. Сики/перемещение диапазона сбрасывают
  состояние, смена delay у echo/chorus пересоздаёт только эту линию задержки.
- Non-looping голос с echo/chorus дозвучивает ограниченный хвост (эхо до 4 с
  / до -60 дБ, chorus — длину линии задержки), затем обычный ITD-drain.
  Pause замораживает состояние, looping сохраняет его через стык.
- Валидация отклоняет невалидные или «сиротские» фильтры без
  `AudioSource` на том же узле; authoring/runtime проверяют их при extraction.

Ограничения: echo delay ограничен 1000 мс (в Unity до 5000), decay <= 0.99,
хвост обрезается на 4 с; отдельного UI-инспектора для этих полей нет —
компоненты задаются сценой/схемой/MCP.

## Области навигации и query-фильтры

- `NavAreaElement` (`game.nav-area.v1`): имя (`1..=64`, ASCII
  alnum/`_-.`), `cost` множитель 0.1..=100 (по умолчанию 1) и мировой AABB
  `min`/`max`. До 32 областей, уникальные имена; невалидные (включая
  неактивные) отклоняются, валидные неактивные игнорируются. При
  пересечении выбирается наименьшая по объёму область, затем меньшая
  стоимость, затем лексическое имя.
- У `NpcDestination` и `NpcNavMeshDestination` появился опциональный
  `area_filter: Option<Vec<String>>` — allow-list активных областей.
  Отсутствие/пустой список разрешает всё (legacy); непустой список
  разрешает только перечисленные активные области и блокирует остальные,
  а неизвестные/неактивные имена отклоняются.
- Grid-навигация (`HeightfieldNavGrid`/`SceneNavigationGrid`) умножает
  стоимость шага и off-mesh links на стоимость области клетки-назначения,
  учитывает минимум в эвристике и исключает заблокированные клетки.
- Полигональный `SceneNavMesh` назначает область по центроиду полигона
  (после обрезки bounds), `find_path` учитывает стоимость, а
  `find_path_filtered`/`waypoints_filtered` — фильтр; цель в исключённом
  полигоне отклоняется. Стоимость области назначения применяется к
  порталам и links, midpoint ссылки область не определяет.
- Fingerprint навигации поднят до `voxy.navigation.fingerprint.v3` и
  включает области и фильтры; изменения стоимости/фильтра вызывают
  перепланирование, отклонённый refresh сохраняет прежнее состояние.
  Editor-overlay учитывает фильтр при предпросмотре маршрута; объёмы
  областей пока не рисуются отдельным overlay.

Ограничения: 2D `NavigationGrid` с равномерным BFS не изменён; области
назначаются полигонам по центроиду без разрезания геометрии; отдельного
`cost_overrides` map нет.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 904 passed, 0 failed (включая
  31 тест частиц, 127 аудио-тестов и 59 navigation-тестов).
- `cargo test -p voxy_audio --lib` — 93 passed, 0 failed.
- `cargo test -p voxy_navigation --lib` — 19 passed, 0 failed.
- `cargo test -p voxy_editor --lib mcp::schemas::tests` — 7 passed
  (каталог из 86 схем), UI-набор 97 passed / 9 ignored, navigation 10 passed.
- `cargo test -p voxy_native_player --lib ui_` — 7 passed / 1 ignored;
  частицы редактора и нативного плеера проверены отдельными тестами.
- `cargo check -p voxy_web --target wasm32-unknown-unknown --lib --tests` — OK.
- Финальный чистый worktree: `cargo fmt --all -- --check`, `cargo clippy
  --locked --workspace --all-targets -- -D warnings`, depgraph source-budget и
  `tools/check_engine_boundaries.py` — OK; `cargo test --locked --workspace
  --lib --bins --tests` — **6876 passed, 0 failed, 432 ignored**. Крупные файлы
  разбиты на подмодули, чтобы уложиться в лимит 1500 production-строк:
  `particles_3d/helpers.rs`, `audio_scene/components.rs`,
  `voxy_audio/src/voice_filters.rs`.
