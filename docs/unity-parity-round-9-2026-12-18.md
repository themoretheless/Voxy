# Unity parity, раунд 9: локализованные аудио/шрифты, collision events и trigger sub-emitter

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-8-2026-12-18.md](unity-parity-round-8-2026-12-18.md).
MCP-каталог 104 → **106** схем (2 localization).

## Локализация: клипы и шрифты

- `AudioLocalizedClip` (`game.audio-localized-clip.v1`) на same-owner
  `AudioSource`: `{ key }`. `extract_scene_audio` разрешает asset-key через
  активную `LocalizationAssetTable` (selected locale → fallback → default)
  и клонирует только `AudioSourceSnapshot.descriptor.asset`; authored
  `AudioSource.asset` не меняется; missing key/translation оставляет
  авторский ассет. Хосты-загрузчики уже читают snapshot (native load_scene_clips,
  web sound, editor audio_play); исправлены editor `audio_play::input_observations`
  (package export) и `portable_play::capture_audio`, которые раньше сканировали
  authored `AudioSource.asset` — теперь берут resolved asset из snapshot.
- `UiLocalizedFont` (`game.ui-localized-font.v1`) на same-owner `UiElement`:
  `{ key }`, значение asset table трактуется как имя шрифта; extraction
  подменяет только `UiText.font` в snapshot-клоне. Missing key/translation
  оставляет authored font; textless element — валидный no-op. Same-owner
  UiElement обязателен, невалидные ключи/неактивные владельцы валидируются.
- `resolve_scene_localized_asset(scene,key)` — общий lookup.
  `resolve_all_scene_ui_localized_font_keys(scene)` добавлен и подключён в
  `scene_resources::scene_font_ids` (union authored + resolved localized
  fonts, скрытые/inactive включены, 8-font budget), иначе хосты не
  загрузили бы localized font и `prepare_ui_text` падал бы
  `missing UI font`. Native/editor/web все читают `scene_font_ids`.
- Приоритет: sprite/UI image resolution → localized image texture (только
  texture) → text formatting → localized font; все изменения только в
  snapshot.
- Тесты: localization 45, ui_scene 88, audio 176; всего gameplay 1210.
- Ограничения: preload идёт для активной локали (смена locale требует
  reload кэша); web Sound::status ещё показывает authored asset; prefab
  recipe scan идёт по authored JSON; `UiTooltip.font` не локализуется.

## Частицы: collision events и trigger sub-emitter

- `ParticleCollisionEvent3D { owner: NodeId, emitter: u32, particle: u32,
  module: u32, position, normal, speed, bounced, killed }` для WorldCollision:
  position — точка контакта на грани до 1e-4 skin push-out, normal — внешняя
  нормаль, speed — pre-response |velocity|, bounced = !kill, killed = контакт
  удалил частицу (kill или death от lifetime_loss). Естественное истечение в
  том же шаге логируется с killed=false. Порядок: particle index → module
  index; cap `MAX_COLLISION_EVENTS=256` (последние 256), prewarm пишет
  события, `clear()` очищает log. API `collision_events()`,
  `drain_collision_events()`, `clear_collision_events()`.
- `ParticleModule3D::Trigger` расширен: `emit_on_enter: Option<String>`,
  `emit_on_exit: Option<String>`, `emit_count` 1..=64 (default 1),
  `emit_max_depth` 1..=8 (default 1), `emit_inherit_velocity` 0..=1
  (default 0). Target — уникальное имя активного эмиттера; проверяется
  существующим link-checker при build/sync/spawn/set_emitter.
  Триггерные переходы ставят emission-запросы в очередь; после цикла
  интеграции (в порядке particle/module, до death sub-emitter правил)
  спавнятся дети в точке триггерной частицы с descriptor цели,
  скоростью `parent_velocity*emit_inherit_velocity`, глубиной depth+1;
  ограничение глубины emit_max_depth/MAX_DEPTH и capacity. `kill` и emit
  применяются оба; без target RNG не расходуется.
- WorldCollision/Trigger semantics предыдущего раунда сохранены; 145
  particle-тестов (16 новых), legacy goldens неизменны.
- Ограничения: события наследуют point-ray/one-contact-per-step модель
  WorldCollision; `killed` отражает только контактную смерть; trigger-spawn
  во время prewarm-подшага дочерние частицы догоняют остаток prewarm только
  если их target emitter — сам prewarm-target.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1210 passed, 0 failed.
- `cargo test -p voxy_editor --lib mcp::schemas::tests` — 7 passed
  (каталог 106); editor audio_play 8 passed/1 ignored, portable_play 2 passed.
- `cargo check -p voxy_web --target wasm32-unknown-unknown --lib --tests` — OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7228 passed, 0 failed,
  432 ignored**. AudioReverb/AudioCone вынесены в
  `audio_scene/components.rs` для line budget.
