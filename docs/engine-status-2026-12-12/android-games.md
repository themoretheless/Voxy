# ENG-11 · Игры Android и перенос сохранений

Все девять запусков прошли в изолированном эмуляторе Android 15, API 35,
arm64-v8a, SwiftShader. Для каждой игры установлен обычный APK, APK с записью
ввода и APK для живого управления. В каждом запуске проверены байты самой
игры, идентификатор процесса, активное окно и снимок экрана. У обычных
сборок выключена отладка. Все APK подписаны локальным ключом разработки.
Устройство без физического динамика, проверка звука ограничена счётчиками
микшера. Измерений мобильной частоты кадров здесь нет.

| Игра | Обычный запуск | Запись ввода | Ввод через Android и возврат | Сохранённый тик → тик плеера |
| --- | --- | --- | --- | --- |
| Sky Relay | [APK](android/sky-relay/ordinary.json) · [кадр](android/sky-relay/ordinary.png) | [222 тика](android/sky-relay/replay.json), [17 состояний](android/sky-relay/samples.json) | [Пьедестал, возврат и движение](android/sky-relay/live.json) · [кадр](android/sky-relay/podium.png) | [2776 → 2777](android/sky-relay/resumed.png) |
| River Run | [APK](android/river-run/ordinary.json) · [кадр](android/river-run/ordinary.png) | [173 тика](android/river-run/replay.json), [19 состояний](android/river-run/samples.json) | [Сброс, пролом, мост и ремонт](android/river-run/live.json) · [мост](android/river-run/bridge.png) | [2533 → 2534](android/river-run/resumed.png) |
| Atelier | [APK](android/atelier/ordinary.json) · [кадр](android/atelier/ordinary.png) | [111 тиков](android/atelier/replay.json), [19 состояний](android/atelier/samples.json) | [Смена отделки, скрытие баннера и приближение](android/atelier/live.json) · [кадр](android/atelier/detail.png) | [4226 → 4227](android/atelier/resumed.png) |

Для всех трёх записей 55 наблюдений и переходы совпали с настольной
версией. Используется одно и то же содержимое VPAK. Непрерывные запуски
с ручными событиями начинались с ранее накопленного прогресса в отдельных
тестовых профилях. Их номера тиков зависят от времени ввода.

## G-13 и R-13 · P1 · L · запуск своего пакета

[Сборщик](../../mobile/android/build.py#L100) копирует ограниченный по размеру
пакет во временную папку и проверяет его настольным плеером до упаковки.
Для записи или наблюдения за объектами проверяется также вход на первом
запуске. В APK попадают те же байты. Имя приложения содержит первые
20 знаков SHA-256. У нового содержимого отдельные настройки и сохранения.
Диагностика имеет суффикс `.qa` либо `.replay`. Сборщик проверяет формат
и выравнивание библиотеки arm64 и сериализует работу с общей выходной
библиотекой. Ключ разработки остаётся в каталоге сборки.

## R-14 · P0 · M · возврат после выгрузки приложения

При уходе в фон сбрасывается ввод и сохраняется один слот `resume`
размером до 16 МиБ в закрытом каталоге игры. [Загрузка](../../crates/voxy_native_player/src/mobile/save.rs#L25)
принимает совместимый снимок или запускает новую сессию с предупреждением.
Если снимок повреждён, повторный уход в фон сохраняет старый файл без
изменений. [Тесты](../../crates/voxy_native_player/src/mobile/tests.rs#L26)
включают непрерывную игру, повреждение слота, два источника ввода и поворот.
[Сценарий](../../mobile/android/qualify_game.py#L307) проверяет возврат
в тот же процесс, повторное сворачивание и восстановление после завершения
процесса. Снятое при паузе наблюдение совпало с восстановленным на Android
и в настольном плеере. На компьютере игра затем продвинулась на один тик.

## R-16 и R-21 · P1 · M · снимок и системные жесты

[Захват](../../mobile/android/qualify_game.py#L154) ждёт активного игрового
окна, двух непустых чтений одного размера и проверяет цвета в центре.
PNG строится из проверенного буфера. Это исключает подмену проверенного
кадра отдельным снимком во время смены ориентации.

В окне 2340×1080 Android перехватил нажатие на кнопку моста в точке
(1145, 1000). После начала касания пришла отмена. Действие не выполнилось.
[Область интерфейса](../../crates/voxy_native_player/src/mobile/hud.rs#L58)
учитывает системные границы. Для полноэкранного окна или устаревшего
ответа учитываются также отступы 16 dp сверху и сбоку, 40 dp снизу,
с ограничением каждого отступа шестой частью соответствующего размера.
В проверенном окне это прямоугольник с началом (44, 44) и размером
2252×926. Кнопке соответствует точка (1146, 901). Рендер и обработка
событий используют взаимно обратные преобразования. Мир занимает весь
экран. Отмена касания по-прежнему отменяет действие. При реальном изменении
размера окно сбрасывает захват, повтор того же размера его сохраняет.

## Повторение

Для macOS или Linux установите JDK, Android SDK с платформой 35,
Build Tools 35.0.0 и NDK, укажите `ANDROID_HOME` и `ANDROID_NDK_HOME`.
Плеер и каталог `desktop` получаются при [проверке настольной версии](../desktop.md#проверки).
Пример сборки одного обычного приложения для arm64 с API от 26

```sh
rustup target add aarch64-linux-android
python3 mobile/android/build.py --check
python3 -m unittest discover -s mobile/android
python3 mobile/android/build.py --orientation landscape --player target/release/voxy_player \
  --game "$out/desktop/river-run/game.vpak"
```

Для проверки на отдельном тестовом устройстве задайте `SERIAL` и добавьте
`adb` в PATH. Установка обновляет приложения с тем же идентификатором.
Проверка управляет экраном и завершает процесс диагностической сборки.
Сценарий выполняется из корня проекта.

```sh
python3 - "$SERIAL" "$out" <<'PY'
import hashlib, subprocess, sys
from pathlib import Path
from mobile.android.qualify_game import LIVE_WATCH
serial, out = sys.argv[1], Path(sys.argv[2])
desktop, player = out / "desktop", Path("target/release/voxy_player")
for game, watched in LIVE_WATCH.items():
    source = desktop / game / "game.vpak"
    app = "dev.voxy.game.g" + hashlib.sha256(source.read_bytes()).hexdigest()[:20]
    watch = [arg for name in watched for arg in ("--watch", name)]
    for suffix, extra, mode in [
        ("", ["--orientation", "landscape"], ["--smoke"]),
        (".replay", ["--qa", "--replay", f"tools/reference_games/{game}.json"], []),
        (".qa", ["--orientation", "landscape", "--qa", *watch], ["--live"]),
    ]:
        apk = Path("target/android") / (app + suffix + "-debug.apk")
        subprocess.run([sys.executable, "mobile/android/build.py", "--player", player,
                        "--game", source, *extra], check=True)
        subprocess.run([sys.executable, "mobile/android/qualify_game.py", "--serial", serial,
                        "--apk", apk, "--player", player, "--desktop", desktop, "--game", game,
                        "--output", out / ("android-" + game + suffix), *mode], check=True)
PY
```

Физические устройства, системные вырезы разных моделей, 16 КиБ на настоящем
ядре Android, аппаратное аудио, сброс GPU и подпись для магазина остаются
отдельными условиями выпуска.
