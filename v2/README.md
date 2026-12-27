# Voxy V2

Компактный самописный 3D + воксельный игровой движок на Rust (`edition = "2024"`, `unsafe_code = "deny"`).
Над тонким кроссплатформенным слоем ОС/GPU/аудио (`wgpu 30`, `winit 30`, `pollster`, `cpal 0.15`) весь код написан с нуля — без `serde`, `glam`, `syn`, `quote`, `egui`, `rapier`, `hecs`, `bevy`, `bytemuck`, `image`, `thiserror`, `gltf`.

## Карта крейтов (15 пакетов)

| Крейт | Назначение |
| --- | --- |
| `v2_math` | Векторы, `DVec3`, `Mat3/4` (`z ∈ [0,1]` RH), `Quat`, camera-relative `Transform`, `Aabb`, `Ray`, sRGB→linear `Color`, безопасный `ByteBuf` |
| `v2_reflect_derive` | Самописный `#[derive(Reflect)]` proc-macro без `syn`/`quote` |
| `v2_ecs` | Sparse-set ECS с поколениями и `added_since`/`changed_since`, `TypeRegistry` + JSON Schema, свой JSON-кодек, `#[reflect(persist)]` снапшоты с ремапом `Entity`, `CommandBus` (Undo/Redo объектов и блоков в одной истории, валидация, `merge_key`) |
| `v2_assets` | Generational `Handle<T>`, `.pak` архивы (`V2PK\x01` + CRC-32), парсеры `.obj` и `.wav`, `AssetServer` с `mtime` hot-reload |
| `v2_audio` | Reflected `AudioBus`/`AudioSource`/`AudioListener`, процедурные SFX, 3D стерео-миксер с ресемплером, опциональный `cpal`-вывод (headless fallback) |
| `v2_world` | Чанки 16×16×16 с `epoch`, палитра блоков, greedy mesher с cross-chunk culling и 4-уровневым baked AO, 3D DDA raycast |
| `v2_physics` | `BoxCollider`, `SphereCollider`, `CapsuleCollider`, неподвижный `MeshCollider` из модели, `RigidBody` с вращением, трением, стопками и сном, тела из нескольких объектов через `Parent`, суставы и моторы `Joint`, зоны `Trigger`, `CharacterController` (swept AABB, ходит по склонам, толкает тела), столкновения со статикой и вокселями, единый `pick_entity_or_voxel` |
| `v2_ui` | Персистентный 8×8 bitmap-атлас (грузится один раз), immediate-mode виджеты, клавиатурное редактирование текста и чисел, авто-инспектор поверх `Reflect` + `CommandBus` |
| `v2_render` | Единый Forward+ PBR конвейер для 3D-мешей и вокселей (`ShadowPass` 2048² → `Sky + PBR + Split-band IBL` → `Tonemap` → `UI`), `#include`-препроцессор WGSL, чистый RGBA8 PNG-энкодер |
| `v2_runtime` | Общий `EngineContext`, `EngineRuntime`, трейт `GamePlugin`, `run_standalone` и headless-рендер |
| `v2_editor` | Обёртка над двумя изолированными `EngineRuntime` (`Edit` / `Play`), `Play/Pause/Step/Eject`, `Undo/Redo/Load/Pack/Save`, создание, соединение и удаление объектов, кисть блоков, MCP JSON-RPC 2.0 сервер (21 инструмент) |
| `v2_arch_guard` | Автотесты на allow-list внешних крейтов, строгий DAG (игра и плеер не зависят от `v2_editor`) и лимиты LOC |
| `examples/sandbox/*` | `v2_sandbox_game` (зависит только от runtime), `v2_sandbox_player` (0 байт редактора) и `v2_sandbox_editor` |

Перенос возможностей первой версии и его порядок описаны в [`PORTING.md`](PORTING.md).

## Ключевые инварианты

1. **Единый источник правды:** один `#[derive(Reflect)]` даёт сериализацию, авто-инспектор, Undo/Redo, `#[persist]` сейвы и JSON Schema для MCP.
2. **Строгий DAG:** игра и плеер зависят только от `v2_runtime`; `v2_editor` — обёртка поверх `EngineRuntime`.
3. **Изоляция Play-in-Editor:** `Play` поднимает отдельный `EngineRuntime` из снапшота; `Stop` просто удаляет его, не трогая авторскую сцену.
4. **Бюджеты под контролем:** `cargo test -p v2_arch_guard` проверяет зависимости и LOC каждого крейта.

## Проект: от редактора до плеера

Папка проекта задаётся ключом `--project` (по умолчанию текущая):

| Файл | Содержимое |
| --- | --- |
| `scene.v2.json` | Сущности и воксели. Блоки записаны по именам, чанки сжаты повторами |
| `assets/` | Модели `.obj` и звуки `.wav`. Компоненты ссылаются на них относительным путём, например `meshes/rock.obj` |
| `game.v2.pak` | Готовая игра: сцена и вся папка `assets/` |

- Редактор при запуске открывает сохранённую сцену, `Save (F5)` пишет её, `Pack` собирает `.pak`.
- Изменённые ассеты подхватываются на ходу. Если файл испорчен или удалён, до исправления работает последняя годная версия, а ошибка видна в нижней строке редактора и в ответах MCP.
- `Save` и `Pack` сначала проверяют, что сцена откроется снова, и заменяют старый файл только целиком записанным новым.
- Нажатие, прокрутка и движение мыши попадают ровно в один шаг игры при любой частоте кадров.
- `AudioSource` без `looping` звучит один раз и сам снимает `playing`. Звук замолкает вместе с объектом и подхватывает заменённый файл.
- Инструменты MCP описывают свои аргументы и отклоняют неизвестные.
- `Pack` останавливается с ошибкой, если модель или звук из сцены не найдены или не читаются.
- Плеер берёт мир из `--pak`, иначе из `game.v2.pak` рядом с исполняемым файлом, иначе из `GamePlugin::setup_world`. Повреждённый архив завершает запуск ошибкой.
- Для мира из сцены `setup_world` не вызывается, поэтому состояние игры нужно хранить в компонентах.

Весь путь проверяет сквозной тест [`pipeline.rs`](examples/sandbox/editor/tests/pipeline.rs): правка, сохранение, повторное открытие, упаковка, удаление проекта и сравнение мира и кадра с запуском в редакторе.

## Правка сцены в редакторе

| Действие | Мышь | Клавиши |
| --- | --- | --- |
| Создать объект | `Add` и тип: куб, сфера, цилиндр, капсула, пирамида, плоскость, зона (`trigger`), пустой | |
| Скопировать выбранный | `Copy` | `Cmd/Ctrl+D` |
| Удалить выбранный | `Delete` | `Delete` или `Backspace` |
| Добавить или убрать компонент | `Add component` внизу инспектора, крестик в заголовке компонента | |
| Соединить с другим объектом или блоком | `Join`, вид сустава, затем клик по цели в сцене | `Esc` отменяет |
| Сделать частью другого тела | `Join`, `Part of`, затем клик по телу. Тело двигается, копируется и удаляется вместе с частями | `Esc` отменяет |
| Прокрутить список или инспектор | Колесо над панелью | |
| Ставить блоки | Выбрать блок в панели `Blocks`, вести с зажатой левой кнопкой | |
| Стирать блоки | `Erase` в панели `Blocks` | `Shift` при активной кисти |
| Вернуться к выбору | Повторный клик по блоку | `Esc` |
| Отменить, повторить | `Undo`, `Redo` | `Z`, `Y` или `Shift+Z` |

- `Join` и `Part of` относятся к выбранному объекту и выключаются, если выбор сменился, например после `Load` или `Undo`. Кисть остаётся активной.
- Новый объект встаёт в центре вида на блоки, объект или сетку. Если места нет, он поднимается до ближайшего свободного.
- Зоны видны как жёлтые рамки. Клик выбирает зону, только если под указателем нет другого объекта.
- Один мазок кисти отменяется целиком. Он остаётся в том слое блоков, где начат, и не заменяет уже стоящие твёрдые блоки.
- Удалённый объект возвращается под тем же `Entity`, поэтому ссылки на него и более ранняя история продолжают работать.
- Правки во время `Play` не попадают ни в сцену, ни в её историю. MCP в это время отклоняет и правки, и `editor.undo`, `editor.redo`, `scene.load`.

Поведение проверяет [`editing.rs`](examples/sandbox/editor/tests/editing.rs) через положения указателя и клавиши.

## Команды (из папки `v2/`)

```sh
# Проверки и тесты
cargo fmt --all -- --check
cargo clippy --offline --workspace --all-targets -- -D warnings
cargo test --offline --workspace

# Самостоятельная игра (без v2_editor)
cargo run --offline --release -p v2_sandbox_player

# Игра, собранная в редакторе
cargo run --offline --release -p v2_sandbox_player -- --pak my_game/game.v2.pak

# Редактор (Play-in-Editor, Inspector, Load/Pack/Save)
cargo run --offline --release -p v2_sandbox_editor -- --project my_game

# Headless MCP-сервер (stdio JSON-RPC 2.0)
cargo run --offline --release -p v2_sandbox_editor -- --mcp

# Headless скриншоты на GPU
cargo run --offline --release -p v2_sandbox_player -- --screenshot target/sandbox_player.png --steps 30
cargo run --offline --release -p v2_sandbox_editor -- --screenshot target/sandbox_editor.png
```
