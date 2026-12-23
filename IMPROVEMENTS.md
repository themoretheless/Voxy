# Предложения по улучшению Voxy

Дата анализа: 22 декабря 2026 года.

Источники: текущий рабочий дифф, `docs/PLAN.md`, `docs/scene-visibility.md`,
`docs/voxy-mcp.md`, `docs/photoreal-anatomy-2026-12-16/VERIFY.md`, код visibility/LOD,
oriented-joint sleep/wake, Code Mode и `.github/workflows/ci.yml`.

Это новые предложения для последующего выбора и выполнения через `tmtl-goals`.
Существующие открытые этапы ENG-01…ENG-12, Original Street, 720 кадров физики,
фотореализм и аппаратная квалификация здесь не дублируются. На момент анализа открытых PR нет.

## Улучшения

- [x] [I-01] [P1] [Надёжность] Восстановить исполняемую проверку visibility/LOD
  - **Место:** `crates/voxy_native_player/Cargo.toml:12-37`,
    `tools/check_scene_visibility.py:83-137`, `docs/scene-visibility.md:23-30`.
  - **Связанная цель:** visibility/LOD (🟡). Объём: **M**.
  - **Предложение:** реализовать отсутствующий
    `crates/voxy_native_player/examples/visibility_sweep.rs` поверх существующих
    загрузчика и renderer API. Использовать реальные visibility/LOD-счётчики и
    framebuffer capture; не воспроизводить ожидаемые числа искусственно. После
    прогона синхронизировать документацию с фактическими результатами.
  - **Эффект:** заявленная приёмка 455 mesh parts и 73 положений камеры станет
    воспроизводимой; сейчас команда сборки завершается отсутствием example target.
  - **Проверка:** `cargo build --locked -p voxy_native_player --example visibility_sweep`,
    затем `python -B tools/check_scene_visibility.py --binary
    target/debug/examples/visibility_sweep <новый-output>`. Повторить штатный
    release-маршрут из документации. Все 73 состояния во всех режимах,
    original/culled PNG побайтно равны, near/far LOD-инварианты выполняются.

- [x] [I-02] [P1] [Тестирование] Закрыть ложнозелёный сценарий визуальной проверки
  - **Место:** `tools/check_scene_visibility.py:113-135`.
  - **Связанная цель:** усиление visibility/LOD после I-01. Объём: **S/M**.
  - **Предложение:** помимо счётчиков и равенства original/culled добавить
    проверку непустых контрольных областей и заранее заданные допуски отклонения
    adaptive от original для near/far и обратного zoom. Не заменять точное
    culling-равенство перцептивной метрикой.
  - **Эффект:** пустой/чёрный кадр или некорректный adaptive render не сможет
    пройти только за счёт правдоподобных triangle counts.
  - **Проверка:** отрицательные контрольные прогоны с намеренно пустым кадром и
    неправильным LOD должны падать; штатные original/culled/adaptive — проходить
    без увеличения допусков под фактическую регрессию.

- [x] [I-03] [P2] [Производительность и память — Гипотеза] Убрать повторные поиски членства и per-island аллокации
  - **Место:** `crates/physics/src/oriented_joints_3d/sleep.rs:469-482`,
    `:571-670`, `:941-961`; вызовы из `:739-813` и `:819-975`.
  - **Связанная цель:** усиление sleep rigid/spring. Объём: **M**.
  - **Предложение:** передавать/использовать component/member индексы вместо
    линейного `island.contains` во вложенных циклах по суставам; не выделять
    полные `body_forces`, `body_torques`, `position` и `slot_root` для каждого
    острова, если можно обойтись общим workspace или компактным индексом.
    Сохранить детерминированный порядок накопления сил и ранний выход.
  - **Ожидаемый эффект (Гипотеза):** устранение повторных
    `O(islands × joints × members)` поисков и кратных аллокаций на вызовах
    wake/settle. Узкое место и выигрыш не считать доказанными без N-02.
  - **Проверка:** сначала N-02; затем не менее пяти чередующихся release A/B-пар
    по правилам `docs/PLAN.md`. Все 8 целевых sleep-тестов и полный physics suite;
    checkpoint bytes, sleep-биты и порядок пробуждения неизменны. При выигрыше
    ниже порога или в пределах шума — откатить.
  - **Итог:** гипотеза отклонена по воротам, код откачен (закрыто без внедрения). Пять A/B-пар
    (101 замер на бинарь) дали ускорение p50 many-small на 10,64 % только для
    раннего выхода, но p99 deep вырос на 28,26 %, mixed на 5,86 %, one-large на
    68,75 %. Membership-only улучшил p50 one-large лишь на 0,97 %. Пороги не
    выполнены; сохранять частичный патч нельзя.

- [x] [I-04] [P2] [Производительность — Гипотеза] Заменить итеративную support-фиксацию на обход графа
  - **Место:** `crates/physics/src/oriented_joints_3d/sleep.rs:829-876`.
  - **Связанная цель:** усиление sleep rigid/spring. Объём: **M**.
  - **Предложение:** заменить внешний цикл до `count`, каждый раз сканирующий все
    constraints, на построение направленного support-graph и BFS/DFS от `WORLD`.
    Использовать те же правила знака `dot(normal, gravity)` и zero-gravity;
    по возможности объединить построение с уже создаваемой adjacency.
  - **Ожидаемый эффект (Гипотеза):** снижение худшего случая с повторных
    `O(bodies × contacts)` сканирований до одного обхода `O(bodies + contacts)`.
    Не применять без подтверждения на N-02.
  - **Проверка:** характеристические тесты длинных цепочек, opposite normals и
    нулевой гравитации; идентичные sleep-решения/checkpoint continuation,
    полный physics suite и сопоставимый release A/B. Нет выигрыша — откатить.
  - **Итог:** гипотеза отклонена по воротам, код откачен (закрыто без внедрения). Пять A/B-пар
    (101 замер на бинарь) дали ускорение p50 deep-support-chain только на 0,13 %
    при целевых 5 %; p99 one-large вырос на 4,79 % при допустимых 3 %. Обратный
    top-to-bottom порядок цепи был зафиксирован в benchmark, но полный solver step
    не подтвердил узкое место.

- [x] [I-05] [P2] [Надёжность/DRY] Заменить числовые проверки MCP-схем на снапшот идентификаторов
  - **Место:** `tools/test_voxy_mcp.py:267-270`, `:629-634`,
    `tools/test_author_routes.py:921-931`, `docs/voxy-mcp.md:11,50`.
  - **Связанная цель:** MCP component schemas (🟡 из-за документации). Объём: **M**.
  - **Предложение:** хранить канонический reviewed snapshot отсортированных schema
    ID и сравнивать весь набор, а не только `count == 127` и три образца.
    Число для живой документации получать из того же snapshot либо убрать
    дублирующее число. Исторические записи в PLAN не переписывать.
  - **Эффект:** тест обнаружит замену/переименование схемы при неизменном количестве;
    исчезнет текущее противоречие `127` в `docs/voxy-mcp.md:11` и `86` в `:50`.
  - **Проверка:** negative tests с удалением, добавлением и one-for-one заменой ID;
    stdio, Streamable HTTP, component authoring и Code Mode после исправления
    Node-среды. Документационная проверка не должна читать исторические логи.

- [x] [I-06] [P2] [Диагностика] Разделить неисправность Node-окружения и ошибку Code Mode
  - **Место:** `crates/voxy_mcp/src/code_mode/js_exec.rs:254-274`, `:353-369`,
    `tools/test_voxy_mcp.py:609-675`.
  - **Связанная цель:** MCP/Code Mode и финальные ворота. Объём: **S/M**.
  - **Предложение:** добавить preflight выбранного `VOXY_NODE_BIN`/Node ≥ 22 и
    сообщать категорию отказа, configured binary, exit status/signal и stderr tail
    при завершении до первого protocol frame. Не маскировать сбой успешным Rush
    fallback; Rush тестировать независимо.
  - **Эффект:** wrapper вида `exec: : not found` будет классифицироваться как
    неисправная среда, а не как неопределённый sandbox/product failure.
  - **Проверка:** отсутствующий binary, старая версия, wrapper с ненулевым выходом,
    валидный Node; отдельные assertions для TypeScript и Rush. Секреты и полное
    окружение процесса в ошибку не включать.

- [x] [I-07] [P2] [Воспроизводимость] Сделать синхронизацию anatomy evidence отслеживаемой и идемпотентной
  - **Место:** `artifacts/sync_photoreal_report.py:13-35`,
    `tools/photoreal-anatomy/verify.py:15-28`,
    `docs/photoreal-anatomy-2026-12-16/VERIFY.md:1,52-56`.
  - **Связанная цель:** усиление анатомического evidence-манифеста (🟢). Объём: **S**.
  - **Предложение:** перенести генератор из временного `artifacts/` в отслеживаемые
    инструменты, заменить безусловное `integration["note"] += ...` идемпотентным
    обновлением и добавить check-режим без записи. Исправить заголовок
    `Проверка состояния (pass 73)` и повторно синхронизировать SHA-256 `VERIFY.md`.
  - **Эффект:** повторный запуск не изменит note/манифест, а проверка сможет
    отличить незапущенную синхронизацию от корректного состояния.
  - **Проверка:** два последовательных запуска дают побайтно одинаковый
    `report.json`; check-режим не меняет файлы; `python tools/photoreal-anatomy/verify.py`
    сообщает `errors=0`. Существующие 4 предупреждения о путях референсов не
    превращать в успешный импорт референсов и не скрывать.

## Новые цели

- [x] [N-01] [P1] Добавить CI-ворота для задокументированных example-целей и GPU-приёмки
  - **Место:** `.github/workflows/ci.yml:57-67`, `docs/scene-visibility.md:23-28`.
  - **Зачем:** отсутствующий `visibility_sweep` не был обнаружен текущими воротами,
    хотя документация представляла его как воспроизводимую проверку.
  - **Результат:** обязательная сборка example на desktop CI; фактический sweep
    на подходящей GPU-lane с сохранением `sweep.json` и краткого summary.
    Сборка не должна выдаваться за GPU-квалификацию.
  - **Объём и начало:** **S/M**. После I-01 добавить build step; измерить длительность
    sweep на Linux software Vulkan и доступном hardware runner, затем выбрать lane
    без неприемлемого замедления PR CI.
  - **Итог:** CI собирает `visibility_sweep` на macOS/Ubuntu/Windows, на Ubuntu
    прогоняет 73 состояния под Xvfb/Mesa software Vulkan и выгружает три `sweep.json`
    и текстовый summary (`docs/scene-visibility.md`). Локально на Apple M4 Max (Metal)
    debug/release sweep прошёл по 73 состояниям в режимах original/culled/adaptive
    (`target/visibility-n01-local-v2`); имя, backend и тип адаптера записаны в `sweep.json`.
    Удалённый GitHub Actions прогон локально не выполнялся; software Vulkan lane не
    объявляется аппаратной GPU-квалификацией.

- [x] [N-02] [P2] Создать release-бенчмарк sleep/wake для множества островов и длинных support-цепочек
  - **Место:** `crates/physics/src/oriented_joints_3d/sleep.rs:739-975`,
    `crates/physics/src/oriented_joints_3d/solver.rs:393-402`, `:582-718`,
    `crates/physics/benches/`.
  - **Зачем:** I-03/I-04 являются гипотезами; существующих sleep-бенчмарков нет,
    а wake вызывается несколько раз на обычном и CCD-путях.
  - **Результат:** воспроизводимые сценарии many-small-islands, one-large-island,
    deep-support-chain и mixed rigid+spring; p50/p99 CPU, серия прогонов,
    фиксированные входы и проверка эквивалентных результатов.
  - **Объём и начало:** **M**. Сначала характеристические checkpoint/sleep-бит
    assertions, затем bench по образцу существующих `crates/physics/benches/`;
    оптимизации принимать только по сопоставимому release A/B.

- [x] [N-03] [P1] Включить MCP и Code Mode маршруты в воспроизводимую CI-среду
  - **Место:** `.github/workflows/ci.yml:63-85`,
    `tools/test_voxy_mcp.py:609-675`, `tools/test_author_routes.py`.
  - **Зачем:** эти Python-наборы сейчас не входят в CI workflow, а локальный
    Code Mode зависит от внешней Node-обёртки и может падать независимо от кода.
  - **Результат:** pinned Node ≥ 22, явный preflight, запуски headless stdio,
    Streamable HTTP, Code Mode, OpenCLI и component authoring с сохранением
    диагностики. Live-editor остаётся отдельной desktop/Xvfb-проверкой;
    недоступный стенд не объявляется пройденным.
  - **Объём и начало:** **M**. Сначала добавить setup/preflight и headless suites
    на одной ОС, затем расширить матрицу после стабилизации времени выполнения.
  - **Итог:** в Linux‑job `check` добавлены `actions/setup-node@v4` с pinned
    `22.14.0`, preflight `node --version` (major ≥ 22) с записью `VOXY_NODE_BIN`
    в `GITHUB_ENV`, сборка debug `voxy_mcp`/`voxy` и последовательный запуск
    (`set -euo pipefail`) `component_schema_snapshot.py`,
    `test_voxy_mcp.py --profile debug --headless` (stdio без живого окна,
    Streamable HTTP, Code Mode TypeScript/Rush + OpenCLI, диагностика раннего выхода
    sandbox) и `test_author_routes.py --profile debug --headless` (все 6 headless
    маршрутов, включая component authoring и OpenCLI/Code Mode) под Mesa software
    Vulkan. Лог пишется в `target/mcp-ci/*.log` и выгружается артефактом даже при
    падении. Live‑editor явно печатается как `NOT RUN` и не засчитывается: режим
    `--headless` в обоих скриптах его не запускает и не резолвит `voxy_editor`,
    а дефолтный запуск без `--headless` сохраняет live‑маршрут обязательным.
    Проверено локально на Apple M4 Max (Metal, `VOXY_NODE_BIN` настоящего Homebrew
    Node): сборка 94 с, вся CI‑тройка команд PASS (`6 passed, 0 failed, 1 not run`);
    отрицательный контроль падает при отсутствии `voxy` рядом с `voxy_mcp`;
    unit‑тесты Python (11), clippy `-D warnings` `voxy_mcp` и `voxy_native_player`,
    `voxy_depgraph` (line‑budget после выноса `render/upload.rs`), границы движка и
    `verify.py` (`errors=0`) зелёные. Обновление 23 декабря 2026: в GitHub Actions
    run `51160670496` на коммите `f70deb315` Linux job упал на раннем clippy
    (`voxy_vulkan` `collapsible_if`), поэтому шаги N‑03, стоявшие в конце job после
    45-минутного `cargo test`, не исполнились ни разу. По факту шаги N‑03 перенесены
    сразу после `Lint workspace all targets` (до полного `cargo test`) и блок
    запуска завёрнут в `xvfb-run` + `bash -euo pipefail -c` (проверены YAML и
    `bash -n`). Фактический прогон на GitHub Ubuntu runner выполнен 23 декабря
    2026 в CI run `51205556933` (коммит `00eed5378`): шаги 12–16 (`Set up pinned
    Node` 22.14.0, preflight, сборка debug `voxy_mcp`/`voxy`, `Run headless MCP,
    Code Mode and author routes` под `xvfb-run`, upload диагностики) завершились
    `success`. Артефакт `mcp-headless-linux-51205556933-1`: component schema
    snapshot PASS (127 IDs), `test_voxy_mcp.py` headless summary PASS (stdio,
    HTTP, Code Mode + OpenCLI, early-exit), `test_author_routes.py` —
    `SUMMARY: 6 passed, 0 failed, 1 not run` (`ALL AUTHOR ROUTES PASS`), где
    единственный `NOT RUN` — `live_editor` (ожидаемо вне `--headless`). N‑03
    закрыта; `live_editor` остаётся отдельной desktop/Xvfb‑проверкой.
    Документация: `docs/voxy-mcp.md`.

## Границы анализа

- Код и существующие файлы планов не изменялись; этот файл — единственный новый артефакт.
- Повторно запускались только read-only поиски и Git/GitHub запросы; полный build/test
  в этом режиме не запускался. Ранее подтверждённые результаты не выдаются за новый прогон.
- Проверены текущие планы, CI, visibility/LOD, sleep/wake, MCP/Code Mode,
  anatomy evidence и прошлые audit/review-индексы. Открытых PR для анализа замечаний нет.
- Долгосрочные аппаратные и визуальные цели не переоценивались и не закрываются этими предложениями.
