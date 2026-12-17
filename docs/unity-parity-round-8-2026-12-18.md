# Unity parity, раунд 8: столкновения/триггеры частиц, pan/blend/Doppler, UI sprites

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-7-2026-12-18.md](unity-parity-round-7-2026-12-18.md).
MCP-каталог 102 → **104** схемы (2 UI-sprite).

## Частицы: WorldCollision и Trigger

- `ParticleModule3D::WorldCollision` (`type: "world_collision"`): `bounce`,
  `dampen` (0..=1), `lifetime_loss` (0..=60 с), `kill: bool`,
  `collides_with: Option<CollisionLayers>` (absent = все). После legacy
  Collider-прохода и интеграции позиции частица тестируется отрезком
  (pre→post position, `SceneQueries::RayQuery { solid: false }`) против
  BoxCollider/active CharacterBody (`SceneQueries` subset) на шаг:
  collision position = hit + normal*1e-4, нормальная компонента отражается с
  `bounce`, касательная/остаток гасятся `dampen`, `lifetime_loss` вычитается
  из lifetime (смерть при age≥lifetime), `kill` убивает. Один контакт на
  частицу+модуль за шаг. `collides_with` — существующий symmetric layer
  filter. Бюджет 16384 единиц (1 на проверенный collider), при исчерпании/
  ошибке оставшиеся пробы шага пропускаются детерминированно. Запрос
  строится только если есть активный эмиттер с WorldCollision; legacy
  эмиттеры коллайдеры сцены не видят. В prewarm (build/sync/spawn)
  работает, в `clear()` без сцены — пропускается. BySpeed видит скорость
  после отскока.
- `ParticleModule3D::Trigger` (`type: "trigger"`): `shape: ParticleFieldShape3D`,
  `offset [3]`, `kill_on_enter`, `kill_on_exit`. Endpoint-sampling после
  интеграции/WorldCollision в локальном пространстве эмиттера; граница
  считается outside. Один Enter на переход outside→inside, один Exit
  обратно; спавн внутри не генерирует birth Enter; умершие/убитые/clear
  не генерируют synthetic Exit. Event log:
  `ParticleTriggerEvent3D { owner: NodeId, emitter: u32, particle: u32,
  module: u32, kind: Enter/Exit, position, killed }`, cap 256 (старые
  вытесняются); API `trigger_events()`, `drain_trigger_events()`,
  `clear_trigger_events()`; `clear()` очищает log/masks. `set_emitter`/sync
  сменой списка модулей перебазирует bitmask без событий. Новые экспорты:
  `ParticleTriggerEvent3D`, `ParticleTriggerKind3D`, `MAX_TRIGGER_EVENTS`,
  `WORLD_COLLISION_QUERY_BUDGET`.
- Legacy золотые хеши RNG/частиц сохранены. 129 particle-тестов (26 новых).
- Ограничения: WorldCollision — точечный центр без радиуса и без CCD,
  один контакт, игнорирует started-inside, только SceneQueries-коллайдеры
  (BoxCollider/CharacterBody; StaticBody3D/RigidBody3D/composites не входят),
  lifetime_loss в секундах. Trigger — endpoint-only (быстрый пролёт за шаг не
  ловится), событийный log — последние 256, runtime-only (без serde),
  sub-emitter на trigger не запускается (только event/kill).

## Аудио: pan_stereo, spatial_blend, doppler_level

- Новые поля `AudioSource` (serde defaults):
  - `pan_stereo: f32` -1..=1 default 0 — финальный линейный per-ear баланс
    после spatial routing: left *= 1 - pan (pan>0), right *= 1 + pan
    (pan<0); 0 — точный identity; суммируется с gain/mute/spatial-цепочкой.
  - `spatial_blend: Option<f32>` 0..=1 default None — None сохраняет legacy
    bool `spatial`; Some(b) при spatial=true смешивает 2D/3D: gains
    `(1-b)·[1,1] + b·3D gains` (cone/occlusion/ILD), low-pass cutoff
    логарифмически между `rate*0.45` и 3D-cutoff, ITD/head-shadow/pinna
    cues `* b`, pinna cutoff к 20 kHz, Doppler amount `* b`. Some(1.0) ==
    legacy 3D bits, Some(0.0) == legacy 2D bits (включая pause-gating),
    spatial=false остаётся 2D. Хелпер `AudioSource::spatial_weight()`.
  - `doppler_level: f32` 0..=1 default 1 — raw Doppler factor масштабируется
    как `1 + level * spatial_weight * (raw - 1)`; 0 выключает сдвиг.
- Все параметры пересчитываются на `synchronize`/`set_source_spatial`/range
  без рестарта voice/cursor. Getter'ы в introspection:
  `source_pan_stereo`, `source_spatial_blend`, `source_spatial_weight`,
  `source_doppler_level`. Константы `AUDIO_SOURCE_PAN_STEREO_*`,
  `AUDIO_SOURCE_SPATIAL_BLEND_*`, `AUDIO_SOURCE_DOPPLER_LEVEL_*`
  экспортированы.
- Checkpoint: поля идут в существующем descriptor JSON (serde defaults),
  legacy wire → 0.0/None/1.0, продолжение bit-exact; validation учитывает
  масштаб ITD/head-shadow/pinna/Doppler через spatial_weight/doppler_level.
- 172 аудио-теста gameplay (8 новых), 106 `voxy_audio`. 104 схемы без
  новых audio-схем; summary `game.audio-source.v1` дополнен.

Ограничения: `spread` не реализован (нужен multi-speaker/стерео-image),
`min_volume/max_volume/rolloff_factor` не добавлялись (нет однозначной
семантики); локальных setters для трёх новых полей нет — только sync;
snapshot pinna поля остаются raw geometry для partial blends. Extraction
max_sources уже является отдельным authored-cap (не равен voice capacity):
runtime принимает over-capacity snapshot; хосты должны передать лимит ≥
числа authored источников (сейчас 128).

## UI: именованные Sprite/атласы

- `UiSpriteElement` (`game.ui-sprite.v1`, на любом узле): `name` (1..=64,
  ASCII alnum/_/-/., уникальные имена active+inactive), `texture` (asset key
  ≤1024), `uv_min`/`uv_max` (0..=1, min<max), `borders [4]` 0..=16384,
  `source_size: Option<[f32;2]>` 1..=16384, `pixels_per_unit:
  Option<f32>` (0..=16384]. До 256 определений; inactive валидируются, но
  не могут быть использованы.
- `UiSpriteImage` (`game.ui-sprite-image.v1`) на узле UiElement: `{ sprite }` —
  активная ссылка на `UiSpriteElement`; неизвестная/неактивная ссылка
  отклоняет extraction (не fallback). Sprite задаёт `texture`, `uv_min/max`,
  `borders`, `source_size` (None очищает authored), `pixels_per_unit` →
  snapshot `pixels_per_unit_multiplier`; same-owner `UiImage` опционален и
  даёт tint/mode/preserve_aspect/fill/fill_center/tile_size (если sprite не
  задал PPU — сохраняет multiplier). Нет `UiImage` → `UiImage::default()`.
  Локализация применяется последней: `UiLocalizedImage` теперь допускает
  `UiImage` **или** `UiSpriteImage` и переопределяет только texture (UV/
  borders/source_size sprite сохраняются).
- Web preload: `ui_texture_keys` теперь сканирует `game.ui-sprite.v1.texture`
  (native/editor читают snapshot); иначе атласы не декодировались бы.
- Snapshot-only изменения, без новых snapshot-полей; 84 ui_scene теста
  (8 sprite), 38 localization. Новые экспорты: `UiSpriteElement`,
  `UiSpriteImage`, `UI_SPRITE_SCHEMA`, `UI_SPRITE_IMAGE_SCHEMA`,
  `MAX_UI_SPRITES`, `MAX_UI_SPRITE_NAME_BYTES`,
  `MAX_UI_SPRITE_PIXELS_PER_UNIT`; обе схемы зарегистрированы в
  `register_scene_presentation`.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1183 passed, 0 failed.
- `cargo test -p voxy_editor --lib mcp::schemas::tests` — 7 passed / 1 filtered
  (catalog roundtrip passes, 104 схемы); UI 97 passed / 9 ignored.
- `cargo check -p voxy_web --target wasm32-unknown-unknown --lib --tests` — OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7201 passed, 0 failed,
  432 ignored**. В первом полном прогоне один раз упал известный
  timing-flaky `project_browser::animation_graph::tests::
  invalid_edit_and_cross_window_conflict_keep_history_and_original`; отдельно
  и в повторном полном прогоне проходит.
