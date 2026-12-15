# Voxy

Voxy — движок на Rust с нативным редактором и отдельным плеером. В редакторе можно собрать сцену из моделей и префабов, настроить игровую логику, запустить её по **F6** и выпустить игру с ресурсами в одном файле `game.vpak`. Плееру не нужны исходники проекта.

[Дорожная карта на 2027–2031 годы](docs/PLAN.md#roadmap) · [Первые 90 дней](docs/PLAN.md#first-90-days)

[Интерфейс редактора и игры](docs/engine-status-2026-12-12/ui/README.md) · [Первый проект и клавиши](docs/desktop.md) · [Своя игра на Rust](examples/host-game/README.md) · [Результаты проверок](docs/engine-status-2026-12-12/README.md) · [Критерии выпуска и открытые задачи](docs/PLAN.md)

![Sky Relay в редакторе Voxy с деревом объектов, сценой и инспектором](docs/engine-status-2026-12-12/ui/sky-relay-scene.png)

[Как смотреть FPS и время кадра](docs/engine-status-2026-12-12/ui/README.md#время-кадра) · [Результаты замеров 1080p на M4 Max](docs/engine-status-2026-12-12/presentation.md)

## Запуск

В готовой сборке откройте **Voxy.app** на Mac или **voxy_editor** из папки Voxy в Windows и Linux. Выберите **Sky Relay**, создайте проект в новой папке и нажмите **F6**. Для пустого проекта выберите **Blank scene** и нажмите **Add cube**.

В рабочей копии понадобятся Rust через rustup, инструменты сборки платформы и драйвер GPU. Версия Rust закреплена в [rust-toolchain.toml](rust-toolchain.toml). Для Linux набор пакетов Ubuntu приведён в [CI](.github/workflows/ci.yml).

```sh
cargo build --locked --release -p voxy_editor --bin voxy_editor --bin voxy_game -p voxy_app --bin voxy_player --bin voxy_qualify
target/release/voxy_editor
```

После изменения сцены сохраните её по **F5**. Кнопка **Build saved game** берёт сохранённые файлы с диска. Нажмите **Run built game**, чтобы попробовать результат. Переносите приложение целиком, включая ресурсы.

## Три редактируемые игры

| Проект | Запуск без редактора | Что проверяет игра |
| --- | --- | --- |
| [Sky Relay](examples/reference-3d-action/README.md) | `target/release/voxy_player examples/reference-3d-action` | Бег и прыжок, камера слежения, маршрут NPC, последовательность колец и финиш |
| [River Run](examples/reference-voxel-destruction/README.md) | `target/release/voxy_player examples/reference-voxel-destruction` | Разрушение и восстановление стены, мост, доступность прохода и сохранение состояния блоков |
| [Atelier](examples/reference-interactive-scene/README.md) | `target/release/voxy_player examples/reference-interactive-scene` | Выбор отделки, мышь и клавиатура, пружина, переключение сцен и звук |

У каждого проекта есть собственный файл лицензии. Для игры с новыми компонентами Rust используйте [независимый пример](examples/host-game/README.md). Команда `python3 tools/create-rust-game.py MyRustGame` создаст его в новой папке и привяжет к этой рабочей копии движка.

## Проверка

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --lib --bins --tests
python3 tools/check_engine_boundaries.py
python3 tools/qualify_desktop.py --bin-dir target/release --output artifacts/desktop-check
```

Последняя команда создаёт чистые проекты, проверяет повторяемость экспорта, удаляет временные исходники и сравнивает прохождение и сохранения в редакторе, плеере и перенесённой сборке. Для каждого прогона выбирайте новую папку вывода. Добавьте `--capture --window --require-hardware --require-frame-budget` для проверки изображений и интервалов отправки кадров в окне при 1920 × 1080.

**Статус** — локальная настольная сборка для проверки. Для публичного выпуска остаются аппаратные испытания, контроль времени кадра и подпись поставки. В [плане](docs/PLAN.md) перечислены также независимые цели браузерной, мобильной, XR и сетевой версий.
