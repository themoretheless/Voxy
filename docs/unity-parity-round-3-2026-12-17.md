# Unity parity, раунд 3: UI Image modes, аудио-поля, SmartFormat, VideoPlayer time/checkpoint, жизненный цикл частиц

Дата: 17 декабря 2026 года. Продолжение [unity-parity-round-2-2026-12-17.md](unity-parity-round-2-2026-12-17.md)
по пробелам из [unity-parity-audit-2026-12-17.md](unity-parity-audit-2026-12-17.md).
Всё нативно для Voxy; импорт ассетов Unity не добавлялся.

## UI Image: Unity-подобные режимы

Новые serde-default поля `UiImage` (схема та же `game.ui-image.v1`, legacy JSON
и рендер без новых полей бит-идентичны):

- `mode: UiImageMode` — `auto` (по умолчанию; нулевые borders → stretch,
  ненулевые → sliced), `simple`, `sliced`, `tiled`, `filled`.
- `preserve_aspect: bool` (по умолчанию false) — вписывание с сохранением
  пропорций по `source_size`, а без него по UV-span; центрируется.
- `pixels_per_unit_multiplier: f32` (по умолчанию 1, >0) — масштаб 9-slice
  borders и шага Tiled по `source_size`.
- `fill_center: bool` (по умолчанию true) — рисовать центральную часть Sliced.
- `fill_method: UiImageFillMethod` — `horizontal`, `vertical`, `radial90`,
  `radial180`, `radial360` (плюс алиасы с подчёркиванием).
- `fill_origin: u8` (0..=1 для осей, 0..=3 для радиальных), `fill_amount`
  (0..=1), `fill_clockwise: bool`.
- `tile_size: Option<[f32;2]>` — логические пиксели одного tile (1..=16384);
  без него pitch берётся из `source_size / pixels_per_unit_multiplier`, иначе
  один tile на весь прямоугольник.
- `source_size: Option<[f32;2]>` — «пиксели спрайта» (1..=16384), для
  preserveAspect и Tiled.

Новые публичные константы/типы: `UiImageMode`, `UiImageFillMethod`,
`MAX_UI_IMAGE_PATCHES=512`, `MIN/MAX_UI_IMAGE_TILE`,
`MAX_UI_IMAGE_SOURCE_DIMENSION=16384`, `UiImage::resolved_mode()`.
Tiled повторяет весь UV-прямоугольник с обрезкой последнего ряда/столбца;
сетка бюджетно ограничена 512 патчами (pitch увеличивается, если не влезает).
Радиальный fill — детерминированная 64-полосная аппроксимация (патчи —
прямоугольники), точность на осевой линии полосы. UV нормализованы, clip
и старый 9-slice сохранены.

Ограничения: нет спрайтов/атласов, `useSpriteMesh`, alpha-hit-test,
материалов и CanvasGroup; радиальные кромки ступенчатые.

## Аудио: поля AudioSource/AudioListener, chorus/echo

- `AudioSource` получил `pitch` 0.01..=3 (default 1; база для runtime pitch и
  Doppler), `mute`, `rolloff_mode: AudioRolloffMode { Legacy, Linear,
  Logarithmic }` (Legacy — прежняя windowed-формула; Linear
  `clamp01((far-d)/(far-near))`; Logarithmic `near/d` с 1 внутри near),
  `priority` 0..=256 (default 128; валидируется/хранится, voice stealing не
  делает), `bypass` (обход только авторской цепочки фильтров). Runtime API:
  `source_muted`, `source_priority`, `source_bypass`, `source_rolloff_mode`.
- `AudioListener` получил `volume` 0..=1 (default 1) и `pause` (default false).
  Громкость масштабирует финальный выход (1.0 — прежний точный путь); pause
  отдаёт нули, не вызывая `Mixer::render`, поэтому курсоры/рампы/фильтры/
  реверб замирают и продолжаются точно. API: `listener_volume`,
  `set_listener_volume`, `listener_paused`, `set_listener_paused`,
  `listener_pause`, `set_listener_pause`.
- `AudioChorusFilter` получил `feedback` 0..=0.95 и `wet_mix_2`/`wet_mix_3`
  0..=1 (второй/третий голос с фазовыми сдвигами LFO); нулевые default дают
  прежний бит-в-бит выход; хвост ограничен 4 с. `AudioEchoFilter.delay_ms`
  расширен с 1000 до 5000 (tail cap остался 4 с).
- Checkpoint: `ListenerMotion` хранит опциональные volume/pause (legacy →
  1.0/false), chorus checkpoint — optional feedback/wet_mix_2/wet_mix_3
  (legacy → 0), echo-валидация обновлена. Старые JSON бит-совместимы.

Ограничение: `priority` пока не влияет на вытеснение голосов; `bypass` не
обходит пространственную цепочку; `AudioReverbFilter`/`AudioMixer` остаются
на следующий раунд.

## Локализация: SmartFormat-подобный форматтер и новые компоненты

- `format_localized_text_for_locale` (и прежний `format_localized_text`):
  - `{count:plural,one=...|few=...|many=...|other=...}` — CLDR cardinal
    правила для `en`, `ru`, `uk`, `be`, `pl`, `cs`, `sk`, `ar`; остальные
    языки — generic one/other. Используется локаль реально найденного
    перевода, а не только запрошенная.
  - `{gender:select,male=...|female=...|other=...}` — точное совпадение,
    затем ASCII case-insensitive, затем `other`.
  - `{value:number}`, `{value:number,0.0}`, `#,##0.00`, `+0.0`.
  - Вложенные плейсхолдеры, экранирование `{{`/`}}`; значения аргументов не
    разворачиваются повторно. Лимиты глубины 8 и вывода 65536 байт
    (аккуратная обрезка по UTF-8 границе); malformed остаётся литералом.
- Новые компоненты: `UiLocalizedTooltip` (`game.ui-localized-tooltip.v1`),
  `UiLocalizedDropdownOptions` (`game.ui-localized-dropdown-options.v1`,
  длина обязана совпадать с `UiDropdown.options`), `UiLocalizedInputHints`
  (`game.ui-localized-input-hints.v1`). Валидация входит в
  `validate_localization_metadata`.
- `LocalizationLocale::set_locale`, `switch_scene_locale(&mut SceneGraph, tag)`;
  события смены локали не вводились — после переключения нужен refresh
  (snapshot пересчитывается на каждом refresh).
- `extract_scene_ui_with_localization` возвращает `(SceneUiSnapshot,
  SceneUiLocalizedExtras { tooltips, dropdown_options, input_hints })`;
  обычный snapshot идентичен `extract_scene_ui`. `SceneUiRuntime` хранит
  extras, hover использует локализованный tooltip, `apply_input_hints_with_extras`
  — локализованные hint'ы; native/web вызывают вариант с extras.
  `localized_dropdown_options(owner)` доступен потребителям.

Ограничения: нет дат/валют, полного ICU; CLDR exact только для перечисленных
языков; editable `UiTextInput.text` не локализуется; событий/async нет.

## VideoPlayer: время, скорость, checkpoint хостов

- `VideoPlayerElement.playback_speed` (default 1, finite 0.05..=16);
  `frame_count()`, `duration_seconds()`; `VideoPlayerState { playback_speed,
  time, ... }`; `SceneVideoRuntime::time(owner)`, `duration_seconds(owner)`,
  `frame_count(owner)`, `seek_time(scene, owner, seconds)` (невалидные → ошибка;
  >= duration зажимается в конец последнего кадра, статус сохраняется),
  `set_playback_speed(scene, owner, speed)` (меняет authored поле и состояние
  без сброса фазы).
- `step` интегрирует `dt * playback_speed`; loop/non-loop крайние случаи
  прежние. Checkpoint version 1 получил опциональный
  `playback_speed_bits` (default 1), `SceneVideoRuntimeCheckpoint::validate()`.
- Editor `PlaySessionCheckpoint` теперь хранит optional `video`, capture/
  restore через `SceneVideoRuntime::checkpoint/restore`; portable play
  capture/restore тоже подхватывает. Native `voxy_player::desktop::save::Slot`
  получил optional `video`, native runtime checkpoint сохраняет/восстанавливает
  часы и скорость. Legacy checkpoint без поля даёт свежий рантайм, который
  обнаруживает authored players на следующем шаге. Web-checkpoint не менялся.
- `seek_time` при loop не заворачивает время, а только зажимает; отдельного
  runtime-only множителя скорости нет (authoring-поле — единственный
  источник).

## Частицы: жизненный цикл эмиссии и новые Shape

- `ParticleEmitter3D` (serde defaults, skip at default, legacy JSON/RNG
  бит-идентичны): `duration` (0 = бесконечно; 0.01..=3600), `looping`
  (default true, игнорируется при duration 0), `start_delay` (0..=3600,
  повторяется каждый цикл), `rate_over_distance` (0..=1000 частиц/ед. пути),
  `bursts: Vec<ParticleBurst3D>` (≤16; time 0..=3600, count 1..=4096,
  cycles 1..=64, interval 0..=3600). Burst времени 0 срабатывает на первом
  положительном шаге; `initial_burst` остаётся немедленным и не зависит от
  start_delay. Время эмиттера — f64 clock; при sync/reactivation/clear/remove
  сбрасывается. `prewarm` намеренно отложен.
- `ParticleShape3D` новые варианты: `cone { angle 25°, radius 1, length 5 }`
  (апекс в начале, радиус ограничен tan угла), `circle { radius 1 }`,
  `hemisphere { radius 1 }`, `rectangle { half_extents [1,1] }` (XZ),
  `donut { radius 1, tube_radius .25 }`. Старые Point/Sphere/Box не менялись;
  валидация 0..=1000, детерминированный сэмплинг.
- Тесты: 50 particle-тестов; legacy RNG/time hash сохранён.

Ограничения: нет prewarm, `simulationSpace/speed`, `rateOverTime` кривых,
`flipRotation`, прочих Shape-параметров.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 996 passed, 0 failed (включая
  27 localization, 134 audio, 50 particle, 24 video, 66 ui_scene).
- `cargo test -p voxy_audio --lib` — 97 passed, 0 failed.
- Editor: schemas 7 passed (каталог 93 схемы), UI 97 passed / 9 ignored,
  play_session checkpoint 11 passed / 3 ignored.
- Native: checkpoint 2 passed, UI 7 passed / 1 ignored.
- MCP-каталог: 90 → 93 схемы (3 localization companion components);
  `docs/voxy-mcp.md` и счётчики в tools/mcp/mod обновлены.
- Финальный чистый worktree на коммите (после разбиения audio-модулей под
  line budget): `cargo fmt --all -- --check`, `cargo clippy --locked --workspace
  --all-targets -- -D warnings`, depgraph source-budget,
  `tools/check_engine_boundaries.py` — OK; `cargo test --locked --workspace
  --lib --bins --tests --no-fail-fast` — **6982 passed, 0 failed, 432 ignored**.
  `audio_runtime/helpers.rs` и `audio_scene/components.rs` вынесены как
  подмодули (`AudioSource`, `AudioRolloffMode` теперь в components).
