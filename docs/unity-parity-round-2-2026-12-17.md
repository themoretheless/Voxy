# Unity parity, раунд 2: трейлы частиц, локализация и VideoPlayer

Дата: 17 декабря 2026 года. Продолжение [unity-parity-2026-12-17.md](unity-parity-2026-12-17.md)
по мотивам модулей Unity 6000.7.0f1 (ParticleSystem TrailModule, Localization,
VideoPlayer/VideoModule). Реализация нативная для Voxy; импорт ассетов Unity
не добавлялся.

## Трейлы/ленты частиц

- `ParticleEmitter3D.trail: Option<ParticleTrail3D>` — serde-default `None`,
  старые сцены не меняются. Поля: `enabled` (по умолчанию true),
  `lifetime` 0.01..=60 с, `min_vertex_distance` 0..=1000 мировых единиц,
  `max_points` 2..=64, `width_start/width_end` 0..=64 логических px,
  `alpha_start/alpha_end` 0..=1.
- Симуляция хранит историю мировых позиций частицы параллельно основному
  массиву (сам `Particle3D` не изменён). Вершины добавляются после каждого
  шага, ограничены `max_points` и расстоянием; история очищается при смерти
  частицы и при `clear`; пауза замораживает трейл. Конфиг трейла
  захватывается при рождении частицы; суб-эмиттер использует трейл
  целевого эмиттера. RNG-поток и legacy-поведение сохранены.
- `ParticleSystem::trail_strips() -> Vec<ParticleTrailStrip3D>` отдаёт ленты
  (tail→head) с цветом и шириной для рендера. `ParticleTrailVertex3D` и
  `ParticleTrailStrip3D` экспортируются из `voxy_gameplay`.
- Редакторский overlay и нативный плеер рисуют сегменты лент как
  ориентированные `UiQuad` с сужающейся шириной и затуханием альфы,
  отсортированные по глубине и помещённые под спрайты частиц. Сегменты за
  камерой/вне clip отбрасываются. В web рендера частиц по-прежнему нет.

Ограничения: ребро ленты — один повёрнутый четырёхугольник с усреднённым
цветом/шириной (без плавных UV-полос и кривых ширины); ленты исчезают
вместе с частицей и не переживают её смерть; окраска/ширина в логических
px без перспективного масштабирования; не более одной новой вершины за
шаг симуляции на частицу.

## Локализация UI-текста

Новые компоненты (все `deny_unknown_fields`):

| Схема | Тип | Назначение |
| --- | --- | --- |
| `game.localization-table.v1` | `LocalizationTable` | сценовая таблица: `default_locale`, `fallback_locale`, `locales`, `entries: Vec<LocalizationEntry { key, translations: BTreeMap<locale, text> }>` |
| `game.localization-locale.v1` | `LocalizationLocale` | выбранная активная локаль (`locale`) |
| `game.ui-localized-text.v1` | `UiLocalizedText` | на том же узле, что `UiElement`: `key`, `arguments: BTreeMap<String,String>` |

- Локаль-теги BCP 47-подобные (ASCII, до 35 байт), до 64 локалей;
  таблица требует непустые `entries`, уникальные ключи/локали, не более
  4096 записей, 16384 переводов, 1 MiB суммарного текста; текст — до 4096
  байт на перевод, ключ — до 128 байт, аргументы — до 16 (имя 128 B,
  значение 1024 B). Разрешены `\n`/`\t`, остальные control-символы
  отклоняются. Невалидные дескрипторы отклоняются и у неактивных узлов.
- Порядок поиска: выбранная локаль → `fallback_locale` → `default_locale`.
  Если ключ/перевод не найден, остаётся авторский `UiElement.text.content`.
  Плейсхолдеры `{name}` заменяются из `arguments`; `{{`/`}}` дают литеральные
  скобки; отсутствующий аргумент остаётся как `{name}`; подставленные
  значения повторно не разворачиваются и не исполняются.
- `extract_scene_ui` разрешает текст в клоне `UiElementSnapshot.descriptor`,
  не мутируя сцену; хосты (editor/native/web) получают готовый текст в
  существующем snapshot-пайплайне. Производные accessibility label/description
  следуют локализованному тексту, если совпадали с авторским; явные другие
  строки остаются как есть.
- Один активный владелец таблицы и один активный выбор локали на сцену;
  дубли отклоняются. `validate_localization_metadata` вызывается из
  `validate_common_game_descriptors` и из extraction.
- Не локализуются: `UiTextInput.text` (редактируемое значение, placeholder
  отсутствует), `UiTooltip.text`, `UiDropdown.options`, `UiInputHints` и
  произвольные явные accessibility-строки, не совпадающие с текстом элемента.

## UI VideoPlayer на последовательности кадров

- `VideoPlayerElement` (`game.video-player.v1`) ставится на тот же узел,
  что `UiElement` + `UiImage`: `frames` (1..=240 ключей/путей текстур,
  каждый непустой ≤1024 байт без control), `frames_per_second` 0.1..=120,
  `loop` (поле `looping`, default true), `autoplay` (default false),
  `start_frame` (0..len-1), опциональное `name` ≤128 байт.
- `SceneVideoRuntime` (до 64 проигрывателей): `build`/`sync`/`step(scene, dt)`,
  `play`/`pause`/`stop`/`seek`/`frame`/`state`. На каждом фиксированном шаге
  рантайм обнаруживает/валидирует проигрыватели, интегрирует время кадра,
  обновляет `UiImage.texture` на текущий кадр (остальные поля `UiImage` —
  uv, borders, tint — сохраняются) и не мутирует дескриптор.
- Loop заворачивает на кадр 0; non-loop держит последний кадр на его
  длительности и переходит в `Stopped`; `stop` возвращает к `start_frame`;
  `pause` замирает, `seek` сбрасывает дробную фазу. Изменение fps сохраняет
  дробную фазу, сокращение `frames` зажимает индекс; выключенный/неактивный
  предок замораживает проигрыватель; удалённый владелец удаляется.
- Тик встроен в общий фиксированный шаг: редакторский `PlaySession.video`
  (ветка `dynamics.step`), нативный `StandaloneRuntime.video` после
  `SceneDynamics::step`, web `Dynamics.video` после `SceneDynamics::step`.
  Web preload ключей кадров расширен (`ui_texture_keys` собирает `frames`).
- `SceneVideoRuntimeCheckpoint` (version 1) реализован с валидацией и
  reconcile настроек, но сохранение/восстановление editor `PlaySessionCheckpoint`
  и native `Slot` пока не включает это поле: после load видео стартует
  с чистого рантайма. Модульные checkpoint API доступны для отдельного
  подключения хостов.

Ограничения: это именно image-sequence плеер — нет декодирования
контейнеров/кодеков (mp4/webm/gif), аудиодорожки, субтитров, URL, скорости,
blend/aspect-fit/render-texture и событий; кадры идут через существующий
UI-текстурный кэш и его бюджеты; правила скрытия tab-page/dropdown не
скопированы.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 946 passed, 0 failed (включая
  39 particle-тестов, 20 video-тестов, 15 localization-тестов).
- `cargo test -p voxy_editor --lib mcp::schemas::tests` — 7 passed
  (каталог из 90 схем); `app::particles` — 4 passed; `app::play_mode` — 4;
  UI-набор — 97 passed / 9 ignored.
- `cargo test -p voxy_native_player --lib particle` — 5 passed; UI — 7
  passed / 1 ignored.
- `cargo check -p voxy_web --target wasm32-unknown-unknown --lib --tests` — OK.
- MCP-каталог расширен с 86 до 90 схем (3 localization + 1 video);
  `docs/voxy-mcp.md` и счётчики в `tools/test_voxy_mcp.py` /
  `tools/test_author_routes.py` / `mcp/mod.rs` обновлены.
- Финальный чистый worktree: `cargo fmt --all -- --check`, `cargo clippy
  --locked --workspace --all-targets -- -D warnings`, depgraph source-budget,
  `tools/check_engine_boundaries.py` — OK; `cargo test --locked --workspace
  --lib --bins --tests` — **6922 passed, 0 failed, 432 ignored**.
  `server_auth` — отдельный прогон 27/27 (3 раза подряд); в общем параллельном
  прогоне один раз наблюдался timing-flaky `scoped_unkeyed_…_epoch_contract`
  (в изолированном и повторном полном прогоне проходит).
