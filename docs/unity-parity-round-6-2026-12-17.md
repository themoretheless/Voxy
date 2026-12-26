# Unity parity, раунд 6: текстуры частиц, AudioMixer, Localized Assets

Дата: 17 декабря 2026 года. Продолжение
[unity-parity-round-5-2026-12-17.md](unity-parity-round-5-2026-12-17.md).

## Частицы: TextureSheetAnimation и текстурированные билборды

- `ParticleEmitter3D.texture: Option<String>` — asset key/path текстуры
  (непустой ≤1024 байт без control); `texture_sheet:
  Option<ParticleTextureSheet3D>` — `tiles_x`/`tiles_y` 1..=16,
  `frame_count` 1..=tiles_x*tiles_y, `frame_start` (frame_start+frame_count ≤
  tiles), `frames_per_second` Option 0.1..=120, `random_start`, `looping`.
  Sheet без texture и выход за сетку отклоняются; все serde-default.
- UV: `[u_min,v_min,u_max,v_max]`, row-major, строка 0 — верх; `fps=None`
  проигрывает по progress жизни, `Some(fps)` — по age*fps; non-looping
  останавливается на последнем кадре, looping заворачивает; `random_start`
  добавляет детерминированный per-particle offset (dedicated hash, не legacy
  RNG). Texture без sheet — UV [0,0,1,1]. API `ParticleSystem::sprite_frame
  (index)`, `particle_texture(index)`, `has_textured_particles()`,
  `particle_texture_keys()`. Новые константы `MAX_PARTICLE_TEXTURE_*`,
  `MIN/MAX_PARTICLE_TEXTURE_FRAMES_PER_SECOND`.
- Native player: `particle_quad_batches` сортирует билборды по глубине,
  прикрепляет UV/текстуру/rotation/tint, объединяет contiguous same-texture
  в `SpriteBatch` меши; текстуры идут через существующий `UiImageTextures`
  cache (UI keys ∪ particle keys, те же asset decode/лимиты/source-stamp
  reload/white fallback). Untextured путь остался прежним (`particle_sprites`);
  порядок overlay: untextured UI/trail → textured/particle → UI images → text.
- Editor: добавлены тестируемые helper'ы `build_textured_batches(system, vp,
  viewport) -> Vec<ParticleSpriteBatch>` (тот же depth sort/coalescing/UV/
  rotation/tint) и `particle_texture_keys(system)`. В editor viewport
  текстурированные батчи **пока не подключены** — нужен particle texture
  cache на Graphics и emission per-batch SceneDraw; сейчас editor рисует
  текстурированные эмиттеры legacy белыми квадами. Web рендера частиц нет;
  preload ключей частиц не добавлялся.
- Legacy JSON/RNG/goldens и `Particle3D` layout не менялись.
- Тесты: 88 particle_3d тестов (8 новых texture-sheet), native particle 9
  (batch/UV/fallback), editor app::particles 7 (helper'ы).

Ограничения: нет редакторской отрисовки textured (helper only), нет GPU
pixel-теста, looping default false (как Unity TextureSheetAnimation по
умолчанию — документировано), web particle renderer отсутствует.

## Аудио: AudioMixerGroup / Snapshot

- `AudioMixerGroupElement` (`game.audio-mixer-group.v1`): уникальное имя
  ≤128 байт, `parent: Option<String>`, `gain` 0..=1 (default 1),
  `bus: Option<u16>` — **root обязан задать bus 0..16**, child обязан
  `bus: None` и наследует root bus; до 32 групп, глубина ≤16, unknown parent/
  цикл/превышение глубины/неактивный предок активной группы отклоняются.
  `AudioSource.mixer_group: Option<String>` (serde default) — при задании
  effective gain = authored gain × произведение gains цепочки, output bus =
  root bus (source.bus остаётся legacy/валидируется); мультипликатор
  `mixer_gain` и `output_bus` попадают в snapshot. Ungrouped source:
  mixer_gain=1, output_bus=descriptor.bus (legacy).
- `AudioMixerSnapshotElement` (`game.audio-mixer-snapshot.v1`): уникальное имя,
  `group_gains: BTreeMap<String,f32>` (≤32, только активные группы, 0..=1,
  абсолютные overrides, не перечисленные — authored gain),
  `transition_seconds: Option<f32>` 0..=5. `AudioMixerSnapshotSelector`
  (`game.audio-mixer-snapshot-selector.v1`, поле `snapshot`) — один активный
  selector; активный selector обязан указывать активный snapshot; дубли
  отклоняются; без selector действуют authored gains.
- Runtime: sync применяет authored gain × mixer_gain и output_bus; локальные
  set_source_gain/ramp/mute композируются с группой; set_voice_bus in-place.
  Смена выбранного snapshot между sync даёт линейный per-voice gain ramp на
  round(transition_seconds×rate) кадров (≤5 с), повторный sync не сбрасывает
  ramp, смена mid-ramp перенацеливает; изменение bus применяется сразу
  (маршрут не рампуется). Checkpoint: optional mixer-поля (mixer_gain bits/
  mixer_bus/mixer_snapshot) только для grouped sources, legacy/ungrouped
  JSON не меняется; mid-transition продолжается точно. Runtime getters:
  source_effective_gain, source_mixer_gain, source_mixer_group,
  active_mixer_snapshot.
- Новые 3 схемы → каталог 99→102. Тесты: 152 audio gameplay (+14), 106
  voxy_audio.

Ограничения: transition — только per-voice gain ramp, не bus; смена snapshot
через редактор компонента + re-extract/sync, отдельного одноразового
runtime API нет; group_gains duplicate JSON keys схлопываются serde BTreeMap
last-wins; отдельного inspector UI для mixer нет.

## Локализация: asset tables и localized UI images

- `LocalizationAssetTable` (`game.localization-asset-table.v1`):
  `default_locale`, `fallback_locale`, `locales`, `entries:
  Vec<LocalizationAssetEntry { key, translations: BTreeMap<locale, asset_key> }>`.
  Правила/лимиты как у текстовой таблицы: BCP47-like локали, уникальные
  ключи, 1..=4096 записей, ≤64 локалей, ≤16384 переводов, ≤1 MiB
  asset-key; ключ ассета непустой ≤1024 байт без control. Одна активная
  asset-таблица; неактивные валидируются.
- `UiLocalizedImage` (`game.ui-localized-image.v1`) на том же узле, что
  `UiElement` + `UiImage`: `key`; при extraction texture берётся из активной
  asset-таблицы по fallback-цепочке (selected locale → fallback → default),
  клонируется только snapshot; authored `UiImage.texture` не меняется;
  missing key/translation оставляет авторскую текстуру. Обязателен
  same-owner UiImage.
- Helper `resolve_all_scene_ui_localized_image_keys(scene) -> BTreeSet<String>`
  — для preload скрытых/inactive владельцев. Web preload исправлен:
  `ui_texture_keys(graph)` добавляет resolved-ключи (иначе web рисовал бы
  белый fallback), с учётом MAX_DECAL_TEXTURES; native/editor уже читают
  snapshot-текстуру. Web `image_assets` статичен на Interface — in-place
  locale switch потребует перезагрузки/нового Interface (native/editor
  обновляют snapshot).
- 2 новые схемы → каталог 97→99 (итого с mixer 102). Тесты localization 37,
  ui_scene 76.

Ограничения: только UI-текстуры; спрайты/аудио/шрифты через asset table не
локализуются; web locale switch без preload; локаль — одна на сцену.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1098 passed, 0 failed.
- `cargo test -p voxy_editor --lib mcp::schemas::tests` — 8 passed
  (каталог 102 схемы).
- Native particle 9 passed; editor app::particles 7 passed.
- `cargo check -p voxy_web --target wasm32-unknown-unknown --lib --tests` — OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7100 passed, 0 failed,
  432 ignored**.
