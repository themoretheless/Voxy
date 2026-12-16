# ENG-11 · Веб-плеер и мобильное окно

## Проверки веб-плеера

Для показа локальной игры соберите `web/build.sh`, запустите `python3 -m http.server
8000 --bind 127.0.0.1 --directory web` и откройте [страницу игры](http://127.0.0.1:8000/game.html).
Через **Open game** или перетаскивание загрузите [follow.vpak](../engine-status-2026-11-11/web-project-package/follow/follow.vpak).
Клавиши WASD перемещают игрока, пробел выполняет прыжок. На сенсорном экране появляются
отдельные кнопки направления и прыжка. В поставку входят `game.html`, `game-clock.mjs`,
`game-sound.mjs`, `game-loader.mjs`,
`pkg/voxy_web.js` и `pkg/voxy_web_bg.wasm`. Для WebGPU нужен защищённый контекст
или локальный сервер. [Пример игры](web-play.png).

| Среда на macOS, M4 Max | Рендер | Результат |
| --- | --- | --- |
| [Chromium 149.0.7827.55, без окна](web.json) | WebGPU и WebGL 2 | 40/40. Для всех пяти пар управления и физики одинаковы пакет, состояние и PNG. |
| [Firefox 151.0, в окне](firefox-webgpu.json) | WebGPU | 27/27. Три сценария управления и 16 анимаций совпали по состоянию с Chromium. Два восстановления сверены с непрерывной игрой на том же такте. |
| [Firefox 151.0, без окна](firefox-webgl.json) | WebGL 2 | 10/10. В [предыдущей проверке автоматического режима](firefox-auto.json) 3/3 с выбором Gl. |
| [WebKit 26.5, без окна](webkit-webgl.json) | WebGL 2 | 10/10. В [предыдущей проверке автоматического режима](webkit-auto.json) 3/3 с выбором Gl. [Кадр](webkit.png). |

[Сверка с нативным плеером](web-native.json) охватывает три самостоятельных
пакета. В каждом из пяти режимов рендеринга проверены все 55 состояний на
506 тиках с десятью переходами между сценами. [Сценарий](../../web/tests/project-reference.mjs)
воспроизводит ввод через окно браузера. В Atelier измерено 88 800 стереокадров PCM,
в Sky Relay 177 600, в River Run 138 400. Максимальная разность RMS от нативного
микшера составила менее 3,34 × 10⁻¹⁶. Акустическая часть
устройства в этот замер не входит.

**R-12 · P0 · M · замена пакета в работающей игре.** После выбора двух файлов
подряд чтение и подготовка на GPU могли закончиться в обратном порядке.
[Загрузчик](../../web/game-loader.mjs) оставляет один активный и один последний
запрос. Промежуточные результаты освобождаются. [Подготовка](../../crates/voxy_web/src/browser/game.rs)
проверяет ошибки валидации, выделения памяти и устройства перед сменой игры.
Установка привязана к тому же устройству. Ошибка оставляет прежнюю игру
доступной. [Звук](../../web/game-sound.mjs) имеет ограниченную очередь,
которая сбрасывается при паузе и замене пакета.

В тесте управления проверяются столкновение, прыжок, отпускание клавиш при потере
фокуса, смена активного пакета, сохранение текущей игры после повреждённого файла и
интерполяция камеры между тактами. Состояния геймпада синтезированы. Несколько
одновременных касаний проверены через CDP. При сравнении движков браузеров различаются
размеры окна и оформление. Пиксели проверяются внутри каждого браузера. Для анимации
проверяются движение в нужной части кадра, переходы, события, root motion, перенос
клипов и точное восстановление изображения для предусмотренных сценариев.

**R-22 · P0 · M · Остановка после потери устройства.** В Firefox при уничтожении устройства
во время настоящего показа браузер иногда переставал вызывать `requestAnimationFrame`.
Счётчик повторно остановился на 31-м такте, 64-м кадре. В дополнительном прогоне
системные таймеры выполнили 40 вызовов, а после первых двух вызовов отрисовки больше
не было. В контроле без потери устройства за то же время поступил 471 вызов.
Устройство сообщило об утрате, вкладка оставалась видимой и имела фокус.

[Планировщик](../../web/game-clock.mjs) проверяет потерю при длительной остановке
кадров. После замены устройства он может продолжить показ по таймеру с целевой
частотой 60 Гц. В очереди остаётся один запрос анимации. При возвращении браузерных
кадров они сразу получают управление. Скрытые вкладки, остановка игры и ожидание
повтора не должны продвигать игру. Первое восстановление в Firefox прошло с
32-го до 63-го такта, повтор после ошибки адаптера с 31-го до 61-го. [Кадр после
повтора](firefox-recovery.png). Во всех четырёх случаях Firefox и Chromium восстановлена
точная контрольная точка, состояние после продолжения совпало с независимым запуском.

В Firefox без окна WebGPU блокируется самим браузером. В этом WebKit API WebGPU
отсутствовал и в окне, и без окна. Если пользователь явно запросил WebGPU, при
ошибке запуска он может выбрать **Open with WebGL 2**. Оба движка проверены с
отключённым WebGPU, переходом по ссылке и загрузкой пакета.
Сборка WebKit из Playwright не квалифицирует Safari. Остались реальные контроллеры,
ввод на мобильных устройствах, Safari, вода в игровом мире и перенос морфинга
между разными скелетами. [Перенос движения и вращения](rigs.md) проверен
на паре скелетов с разными осями и масштабом. В Chromium при переходе
между клипами максимальная разность положения с исходной анимацией
составила 6,09 × 10⁻⁶ м, угла — 3,89 × 10⁻⁵ рад. Стена пропустила только
маркер такта 17. На свободном пути сработали маркеры 17, 54, 77 и 114.
Потеря устройства во время перехода сохранила позу и кадр.

### Повторение

Нужны Rust с `wasm32-unknown-unknown`, `wasm-bindgen-cli 0.2.127`, Node с
встроенным WebSocket, исполняемый файл Chromium и для дополнительных браузеров
`playwright-core` с соответствующими сборками Firefox и WebKit. В прогоне использован
Playwright 1.61.1. `NODE_PATH` может указывать на каталог модулей вне проекта.
Каждый запуск создаёт временные профили и раздаёт только необходимые файлы на
127.0.0.1. В отчёты входят SHA-256 страницы, часов, WASM, JS-обвязки и пакетов.

```sh
web/build.sh
node --test web/tests/game-clock.mjs web/tests/game-loader.mjs web/tests/game-sound.mjs
out=$(mktemp -d)
cargo build --release --locked -p voxy_editor --bin voxy_editor --bin voxy_game -p voxy_app --bin voxy_player
python3 tools/qualify_desktop.py --bin-dir target/release --output "$out/desktop"
python3 tools/web_effects.py --editor target/release/voxy_editor --output "$out/effects"
python3 tools/test_desktop_endurance.py --bin target/release --reference "$out/desktop" --output "$out/endurance"
python3 tools/test_web_browser.py --browser "$CHROMIUM" --output "$out/chrome" --exact-pixels \
  --desktop "$out/desktop" --effects "$out/effects" --endurance "$out/endurance"
python3 tools/test_web_playwright.py --engine firefox --headed --backend webgpu --full \
  --reference "$out/chrome" --output "$out/firefox-gpu" --desktop "$out/desktop" --effects "$out/effects"
for browser in firefox webkit
do
  python3 tools/test_web_playwright.py --engine "$browser" --backend webgl --fallback \
    --reference "$out/chrome" --output "$out/$browser-gl" --desktop "$out/desktop" --effects "$out/effects"
  python3 tools/test_web_playwright.py --engine "$browser" --backend auto \
    --reference "$out/chrome" --output "$out/$browser-auto"
done
```

## Звук воксельного террейна в браузере

Демо `index.html?voxel=1` теперь одновременно владеет реальным
`voxy_world::World` (27 чанков) и аудио-рантаймом. Host
([`browser/audio.rs`](../../crates/voxy_web/src/browser/audio.rs)) строит
синтетическую `SceneGraph` с `AudioListener` в центре персонажа и тремя
пространственными источниками относительно него: `clear-above` (+10 м),
`occluded-below` (−3 м, пересекает твёрдые воксели террейна) и
`rear-right-above` (+4/+4/+6 м, front/back notch + elevation ITD/ILD). Мировые
координаты получаются точной инверсией `voxel_character_position()`
(`world = local*16 + [16,10,16]`). Каждый фиксированный 1/60 с тик host
вызывает `extract_scene_audio_with_voxel_world_cached(..., world, revision,
&mut cache)` и `SceneAudioRuntime`; listener и источники следуют за
персонажем. Кнопка `#sound` в `index.html` включает `AudioContext` по жесту,
PCM уходит в `game-sound.mjs`; `window.voxyDemo.audioStatus()` и wasm-bindings
`voxel_audio_step` / `take_voxel_audio` / `voxel_audio_status` отдают
наблюдаемое состояние. Звуковой аккумулятор `audioTime` независим от
GPU-контактов персонажа, поэтому аудио не замирает при pending-шаге.

Внешний DDA-кэш (`ExternalVoxelOcclusionCache`, ёмкость 8, FIFO) ключуется
точными позициями listener/source и host-ревизией мира; ревизия бампается на
загрузке мира, `destroy_voxel_center`, `pour_voxel_water`,
`start_water_boundary_demo` и `poll_voxel_water`. Статистика
(`builds/reuses/evictions/invalidations/entries/revision`) входит в status.
Полный snapshot террейна не копируется: на ревизию ≤ `32 × 3` ленивых
sample'ов, между ревизиями — O(1) попадания.

Headless E2E: [terrain-audio.mjs](../../web/tests/terrain-audio.mjs) +
[test_web_terrain_audio.py](../../tools/test_web_terrain_audio.py). Проверяются
Chrome Canary 161.0.8219.4 и Edge 159.0.4402.55 в WebGPU и WebGL:

| Наблюдение | WebGPU | WebGL |
|---|---|---|
| settled: `occluded-below` combined / static / voxel | `0.015849 / 1.0 / 0.015849` | `0.015849 / 1.0 / 0.015849` |
| `clear-above` / `rear-right-above` occlusion | `1.0` / `1.0` | `1.0` / `1.0` |
| pinna: clear / below / rear | cutoff `11000 / 6500 / 9085.9 Гц`; ITD `+120 / −120 / +311.1 µs`; rear notch `0.655`, ILD `+0.728 дБ` | то же |
| idle: cache builds / reuses | `204 → 204`; reuses растут (+60) | `201 → 201`; reuses растут (+60) |
| D-движение: builds / listener local x | `→ 216`; x `+0.0208` | `→ 213`; x `+0.0208` |
| `#destroy` (91 блок): revision / invalidations | `1 → 3`; `invalidations 8` | `1 → 2`; `invalidations 8` |
| `#destroy`: `occluded-below` gain | `0.015849 → 1.0` | `0.015849 → 1.0` |

Отчёты и состояния:
[terrain Chrome Canary](audio/browser-e2e/terrain-chrome-canary/report.json),
[terrain Edge](audio/browser-e2e/terrain-edge/report.json). E2E выполнен на
приватной dev-сборке `/tmp/audio_pkg` (`voxy_web_bg.wasm`
`e8ff9663e46e…`, `wasm-bindgen-cli 0.2.127`); отчёты фиксируют SHA-256
wasm/JS; финальная пересборка `web/pkg` остаётся за lead.

Границы: аудио есть только в режиме `voxel=1` (не в `terrain=1`/`gravity=1`/
`waterCheck=1`/animated); синтетическая сцена — демонстрационный host внешнего
`World`, а не произвольный игровой проект; проверены Chrome/Edge WebGPU+WebGL,
не Firefox/Safari. `pinna` — детерминированная аппроксимация (см.
[audio.md](audio.md)), не измеренный HRTF.

## R-15 · P1 · M · одновременное касание и движение

В River Run при удержании направления вторым пальцем нельзя было разрушить
стену. После касания на такте 43 оставалось 39 активных объектов вместо 35.
[Обработчик страницы](../../web/game.html) теперь различает указатель игрового
интерфейса и указатели движения. Он освобождает захват при отмене, потере
фокуса и смене игры. Перетаскивание за пределы восьми пикселей CSS отменяет
нажатие. Совместимое событие щелчка от сенсорного экрана отфильтровано.

[Автотест Chromium](../../web/tests/project-touch.mjs) использует события
сенсорного ввода DevTools с двумя идентификаторами. Он проверяет отмену,
возврат пальца после смещения, потерю фокуса, отдельное срабатывание каждого
из семи нажатий, границы пяти кнопок и восстановление подписи после смены
способа ввода. Совпали 19 состояний из 19 вплоть до такта 173 и при
повороте после такта 141 на [WebGPU](webgpu-touch.json) и [WebGL 2](webgl-touch.json).
Снимки при масштабе 2× [420×820](web-touch-portrait.png) и
[820×420](web-touch-landscape.png) показывают полосу управления вне холста.
После нажатия Reset на такте 168 тот же экземпляр игры продолжил работу
до такта 1 800. На всех девяти дополнительных точках полные наблюдения
WebGPU, WebGL 2 и отдельного плеера совпали. После такта 1 573 куб остался
у борта. [Конечный кадр](web-touch-rest.png). Физический мультитач Safari
и Chrome на телефонах остаётся в плане проверки.

## Демонстрация NativeActivity на Android

[Сборщик APK](../../mobile/android/build.py) выбирает SDK 35, NDK и toolchain
для arm64-v8a, выравнивает архив с проверкой страниц 16 КиБ и проверяет подписи
APK v2 и v3. Подпись предназначена для разработки. На отдельном эмуляторе Android
API 35 со SwiftShader [проверка окна](../../mobile/android/qualify.py) зафиксировала
по девять состояний в [портретной](android-portrait.json) и [альбомной](android-landscape.json)
ориентации. Проверены видимость первого кадра, движение, остановка касанием,
поворот перетаскиванием без снятия паузы, уход в фон, возврат в тот же процесс
с прежней позой и возобновление. При анализе центральной части кадра исключены
системная строка и навигация. [1080×2340](android-portrait.png) · [2340×1080](android-landscape.png).

```sh
python3 -m unittest discover -s mobile/android
python3 mobile/android/build.py --check
python3 mobile/android/build.py --install --device "$SERIAL"
python3 mobile/android/qualify.py --serial "$SERIAL" --output "$out/android"
```

Для запуска задайте `ANDROID_HOME`, `ANDROID_NDK_HOME`, `SERIAL` и путь к adb.
Установка заменяет отладочную сборку с тем же идентификатором. Проверка открывает
NativeActivity, посылает касания и временно возвращается на главный экран.
Эта проверка касается небольшой демонстрации. Для самостоятельных игр
есть [отдельная проверка пакетов, ввода и продолжения](android-games.md).
Для iOS отсутствует iPhoneOS SDK. Нужны также физические устройства Android,
iOS, OpenXR и проверка восстановления после реального сброса GPU.
