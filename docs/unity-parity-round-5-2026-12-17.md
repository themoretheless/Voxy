# Unity parity, раунд 5: кривые частиц, NavAgent и UI CanvasGroup

Дата: 17 декабря 2026 года. Продолжение
[unity-parity-round-4-2026-12-17.md](unity-parity-round-4-2026-12-17.md).

## Частицы: кривые и градиент over lifetime

- Новые типы (serde, `deny_unknown_fields`):
  - `ParticleCurve3D { constant: f32 = 1.0, keys: Vec<ParticleCurveKey3D { time, value }> }`
    — до 16 ключей, строго возрастающее `time` в `0..=1`, finite значения
    `0..=16`; линейная интерполяция, clamp вне диапазона; пустые keys +
    constant — identity.
  - `ParticleGradient3D { constant: [f32;4] = [1;4], keys: Vec<ParticleGradientKey3D { time, color }> }`
    — до 16 ключей, RGBA 0..=1, линейная интерполяция.
- Поля `ParticleEmitter3D` (serde default/skip, legacy JSON бит-идентичен):
  `color_over_lifetime: Option<ParticleGradient3D>`,
  `size_over_lifetime: Option<ParticleCurve3D>`,
  `rotation_over_lifetime: Option<ParticleCurve3D>`.
- Семантика: градиент — множитель к spawn-цвету (после color_jitter и
  ColorBySpeed), заменяет `color_end`; size curve — множитель spawn-размера,
  заменяет `size_end`; rotation curve — множитель `angular_velocity` (с
  RotationBySpeed). Порядок: BySpeed → curves → billboard rotation. Оценка по
  `progress=age/lifetime` после `age += dt`; на spawn также curve(0). Хост
  по-прежнему линейно интерполирует host-visible поля, поэтому для
  curve-enabled эмиттеров оба конца переводятся в текущее значение; alpha-
  fade `(1-progress)` сохраняется: итоговая альфа = spawn_alpha × gradient_alpha
  × (1-progress). При снятии curve базовые значения восстанавливаются.
- Trails: при градиенте цвет каждой вершины ленты — текущий sample (не
  по-вершинный градиент); документировано.
- Legacy default path early-return без арифметики и RNG; goldens сохранены.
- Новые public types экспортируются из `voxy_gameplay`; sample схемы
  `game.particle-emitter-3d.v1` содержит три поля с ключами. Новых схем нет.

Ограничения: нет стартовых MinMaxCurve (lifetime/speed/size), нет отдельных
velocity/alpha-кривых (alpha закрыта градиентом), нет абсолютных градиентов
и per-axis rotation curves.

## Навигация: `NavAgentElement` (`game.nav-agent.v1`)

- Компонент на том же владельце, что `CharacterBody` + `NpcDestination`:
  `speed 0.1..=100`, `acceleration 0..=1000`, `angular_speed 0..=3600`,
  `stopping_distance 0..=100`, `auto_braking`, `auto_repath`,
  `avoidance_priority u16 0..=256`, `avoidance_radius 0.1..=20`; serde
  default/deny_unknown_fields; Default = 3.5, 8, 120°, 0, true, true, 50, 0.5.
  До 32 активных агентов; неактивные валидируются только по полям; активные
  требуют same-owner CharacterBody+NpcDestination (ошибки
  `AuthoredNavAgent`/`NavAgentOwner`).
- `NavigationFollower`/`step_navigation_followers`: per-follower speed state;
  ускорение ≤ acceleration*dt; `auto_braking` тормозит по
  `sqrt(2*a*remaining)`; остановка в `stopping_distance` без перелёта;
  промежуточные waypoints — точный clamp; `acceleration==0` — instant
  (legacy-like). Новые `current_speed()`/`current_velocity()`.
- Поворот: `angular_speed` разворачивает +Y-ориентацию (engine local -Z
  forward) к движению через CharacterMotion.angular_displacement, с ограничением
  `angular_speed*dt`; пропускается, если активен `AngularMotion`. По
  умолчанию 120° — агент поворачивается; 0 отключает.
- Avoidance: детерминированное позиционное разделение по предсказанным
  центрам в пределах `r_i+r_j`; доля `p_i/(p_i+p_j)` (меньший priority
  уступает больше; равные делят поровну), фиксированный касательный сдвиг
  0.5 для встречного разъезда, tie-break +X/+Z, полный сдвиг ≤ speed*dt,
  суммирование в порядке slice. Не RVO и не учитывает legacy followers.
- Fingerprint намеренно не включает параметры движения (они не меняют
  маршрут); изменение всех agent-полей → Unchanged, revision/route те же.
- Legacy-владельцы без NavAgentElement идут старым путём (bit-identical).
  `auto_repath` пока metadata; stopping_distance — только последняя цель;
  `avoidance_radius` не инфлуирует grid; редакторский Play всё ещё использует
  `NpcRoute::steering`/CharacterBody.speed — NavAgent работает через
  NavigationFollower API (см. ограничения).

## UI: `UiCanvasGroup` (`game.ui-canvas-group.v1`)

- `UiCanvasGroup { alpha: 0..=1 (1), interactable: bool (true),
  blocks_raycasts: bool (true), ignore_parent_groups: bool (false) }` — на
  любом узле (включая не-UiElement обёртку); до 64 групп; валидация finite
  alpha без clamp; `{}` = нейтральные defaults.
- alpha: применяется к собственному UiElement группы и всем UI-потомкам,
  умножет `color[3]`, `UiText.color[3]`, `UiImage.tint[3]` в snapshot-копии;
  вложенные группы перемножаются; геометрия/clip неизменны; сцена не
  мутируется. `alpha=0` остаётся hit-testable/focusable.
- interactable=false: поддерево исключается из focus order/direction,
  pointer activation/controls, text focus/editing, wheel/pinch/drag/
  scrollbar, dropdown, hover tooltip и accessibility activation; существующий
  focus/text focus очищается на следующем refresh; hit regions остаются
  disabled occluder'ами; визуал/состояние сохраняются.
- blocks_raycasts=false: эффективное AND по предкам; регионы поддерева
  удаляются из pointer router → press/scroll/dropdown/hover проходят ниже;
  keyboard focus/activation/accessibility/programmatic/scroll_owner и визуал
  остаются. ignore_parent_groups начинает новый context (свои alpha/flags
  действуют, предки игнорируются).
- `UiElementSnapshot` получил `group_alpha`, `interactable`, `blocks_raycasts`
  (+ helpers `interactive()`/`raycast_target()`); все in-repo literals
  обновлены (editor ui_scrollbar/ui_text_caret, native render, tooltip).
  Accessibility `enabled` = `element.interactive()`. Checkpoint-кодеки
  получили optional serde-default поля (legacy JSON без изменений).
- Host-код не требует изменений кроме literals; UI runtime respect effective
  флаги.

Ограничения: синтетические overlay (focus ring, control_overlay_rects,
scrollbar thumb) не масштабируются по alpha; hover/tooltip gated флагами;
in-flight captures сбрасываются на refresh.

## Интеграция

Новые схемы: `game.ui-canvas-group.v1` и `game.nav-agent.v1` → MCP-каталог
95 → **97**. Экспортированы `UiCanvasGroup`, `UI_CANVAS_GROUP_SCHEMA`,
`MAX_UI_CANVAS_GROUPS`, `NavAgentElement` и `MAX/MIN_NAV_AGENT_*`.
Регистрации добавлены в `register_scene_presentation` (UI) и
`register_routes_and_triggers` (nav). Sample `UiCanvasGroup` в ui-схеме;
`game.nav-agent.v1` sample — `NavAgentElement::default()`. Обновлены счётчики
`mcp/schemas.rs`, `mcp/mod.rs`, `tools/test_voxy_mcp.py`,
`tools/test_author_routes.py`, `docs/voxy-mcp.md`.

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1067 passed, 0 failed.
- Editor schemas 8 passed; navigation 10 passed.
- UI-наборы, particles_3d (80), navigation (85) — см. детали агентских
  прогонов.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7062 passed, 0 failed,
  432 ignored**.
