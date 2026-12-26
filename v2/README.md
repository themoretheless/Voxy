# Voxy V2

Компактный самописный 3D + воксельный игровой движок на Rust (`edition = "2024"`, `unsafe_code = "deny"`).
Над тонким кроссплатформенным слоем ОС/GPU/аудио (`wgpu 30`, `winit 30`, `pollster`, `cpal 0.15`) весь код написан с нуля — без `serde`, `glam`, `syn`, `quote`, `egui`, `rapier`, `hecs`, `bevy`, `bytemuck`, `image`, `thiserror`, `gltf`.

## Карта крейтов (15 пакетов)

| Крейт | Назначение |
| --- | --- |
| `v2_math` | Векторы, `DVec3`, `Mat3/4` (`z ∈ [0,1]` RH), `Quat`, camera-relative `Transform`, `Aabb`, `Ray`, sRGB→linear `Color`, безопасный `ByteBuf` |
| `v2_reflect_derive` | Самописный `#[derive(Reflect)]` proc-macro без `syn`/`quote` |
| `v2_ecs` | Sparse-set ECS с поколениями и `added_since`/`changed_since`, `TypeRegistry` + JSON Schema, свой JSON-кодек, `#[reflect(persist)]` снапшоты с ремапом `Entity`, `CommandBus` (Undo/Redo + валидация + `merge_key`) |
| `v2_assets` | Generational `Handle<T>`, `.pak` архивы (`V2PK\x01` + CRC-32), парсеры `.obj` и `.wav`, `AssetServer` с `mtime` hot-reload |
| `v2_audio` | Reflected `AudioBus`/`AudioSource`/`AudioListener`, процедурные SFX, 3D стерео-миксер с ресемплером, опциональный `cpal`-вывод (headless fallback) |
| `v2_world` | Чанки 16×16×16 с `epoch`, палитра блоков, greedy mesher с cross-chunk culling и 4-уровневым baked AO, 3D DDA raycast |
| `v2_physics` | `BoxCollider`, `RigidBody`, `CharacterController`, axis-separated swept AABB по статике и вокселям, единый `pick_entity_or_voxel` |
| `v2_ui` | Персистентный 8×8 bitmap-атлас (грузится один раз), immediate-mode виджеты, клавиатурное редактирование текста и чисел, авто-инспектор поверх `Reflect` + `CommandBus` |
| `v2_render` | Единый Forward+ PBR конвейер для 3D-мешей и вокселей (`ShadowPass` 2048² → `Sky + PBR + Split-band IBL` → `Tonemap` → `UI`), `#include`-препроцессор WGSL, чистый RGBA8 PNG-энкодер |
| `v2_runtime` | Общий `EngineContext`, `EngineRuntime`, трейт `GamePlugin`, `run_standalone` и headless-рендер |
| `v2_editor` | Обёртка над двумя изолированными `EngineRuntime` (`Edit` / `Play`), `Play/Pause/Step/Eject`, `Undo/Redo/Load/Pack/Save`, MCP JSON-RPC 2.0 сервер (17 инструментов) |
| `v2_arch_guard` | Автотесты на allow-list внешних крейтов, строгий DAG (игра и плеер не зависят от `v2_editor`) и лимиты LOC |
| `examples/sandbox/*` | `v2_sandbox_game` (зависит только от runtime), `v2_sandbox_player` (0 байт редактора) и `v2_sandbox_editor` |

## Ключевые инварианты

1. **Единый источник правды:** один `#[derive(Reflect)]` даёт сериализацию, авто-инспектор, Undo/Redo, `#[persist]` сейвы и JSON Schema для MCP.
2. **Строгий DAG:** игра и плеер зависят только от `v2_runtime`; `v2_editor` — обёртка поверх `EngineRuntime`.
3. **Изоляция Play-in-Editor:** `Play` поднимает отдельный `EngineRuntime` из снапшота; `Stop` просто удаляет его, не трогая авторскую сцену.
4. **Бюджеты под контролем:** `cargo test -p v2_arch_guard` проверяет зависимости и LOC каждого крейта.

## Команды (из папки `v2/`)

```sh
# Проверки и тесты
cargo fmt --all -- --check
cargo clippy --offline --workspace --all-targets -- -D warnings
cargo test --offline --workspace

# Самостоятельная игра (без v2_editor)
cargo run --offline --release -p v2_sandbox_player

# Редактор (Play-in-Editor, Inspector, Load/Pack/Save)
cargo run --offline --release -p v2_sandbox_editor

# Headless MCP-сервер (stdio JSON-RPC 2.0)
cargo run --offline --release -p v2_sandbox_editor -- --mcp

# Headless скриншоты на GPU
cargo run --offline --release -p v2_sandbox_player -- --screenshot target/sandbox_player.png --steps 30
cargo run --offline --release -p v2_sandbox_editor -- --screenshot target/sandbox_editor.png
```
