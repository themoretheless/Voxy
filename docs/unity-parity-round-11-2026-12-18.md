# Unity parity, раунд 11: velocity-obstacle avoidance, UI button transitions, AudioSource spread

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-10-2026-12-18.md](unity-parity-round-10-2026-12-18.md).
MCP-каталог 108 → **109** схем (1 UI button transition).

## Навигация: velocity-obstacle local avoidance

- `NavAgentElement` получил serde-default поля: `avoidance_mode:
  NavAvoidanceMode { positional (default), velocity_obstacle }`,
  `avoidance_time_horizon` 0.5..=10 (default 2), `avoidance_strength` 0..=1
  (default 1), `neighbor_distance` 0.5..=32 (default 4). Legacy positional mode
  не изменён. Новые константы `*_NAV_AGENT_AVOIDANCE_TIME_HORIZON`,
  `*_NAV_AGENT_AVOIDANCE_STRENGTH`, `*_NAV_AGENT_NEIGHBOR_DISTANCE`,
  `NavAvoidanceMode` экспортированы.
- Ядро `voxy_navigation::avoidance`: `VelocityObstacleAgent`, `valid()`,
  `sampled_velocity_obstacle_velocities`, `MAX_AVOIDANCE_CANDIDATES=31`,
  `MAX_AVOIDANCE_AGENTS=32`, `AVOIDANCE_CLEARANCE_MARGIN=0.05`.
- Алгоритм (sampled one-tick VO, не полный ORCA LP): 31 кандидат вокруг
  preferred velocity (`preferred`, ±k·22.5° полная/половинная скорость,
  half-speed preferred, stop), все ≤ preferred magnitude (учитывает
  acceleration/braking/remaining distance). Для outranking соседей в
  `neighbor_distance` предсказывается движение с last accepted velocity;
  earliest TTC против combined radius+margin в `[0, horizon]`; penalty
  `1000 + 100*(1 - ttc/horizon)`; выбор — минимум collisions, затем max
  progress `v·preferred`, затем минимальное отклонение от previous velocity,
  затем candidate order. Меньший `avoidance_priority` outranks; равные
  приоритеты — slice order (ранний держит курс, поздние уступают), чтобы
  симметричные head-on не дедлочились. `avoidance_strength` линейно смешивает
  preferred→selected. Facing/rotation/current_velocity и post-step sweep
  сохранены; выбранное смещение clamp к planned displacement; single-agent VO
  совпадает с positional tick-for-tick. Fingerprint-тест обновлён (новые поля
  не влияют на fingerprint).
- 43 `voxy_navigation` теста (+8), 112 navigation gameplay (+10), всего
  gameplay 1288. Покрыты head-on (min distance 1.0541 > sum radii 1.0),
  crossing (1.0515), priority, strength, horizon=0.5, 32-agent flow,
  determinism.
- Ограничения: одна тиковая оценка, нет lateral acceleration bound; equal
  priority slice-order асимметрия; only agent followers в slice; уже
  перекрывающиеся агенты не разводятся гарантированно; стены не входят в VO
  (waypoint/sweep); auto_repath остаётся metadata.

## UI: button color transitions

- `UiButtonTransition` (`game.ui-button-transition.v1`) на same-owner
  `UiElement`: `normal_color`, `hover_color`, `pressed_color`,
  `disabled_color` ([f32;4], finite 0..=1), `fade_duration` 0..=10 (default
  0.1); все serde-defaulted, defaults normal white/hover 0.96/pressed 0.78/
  disabled 0.78 alpha0.5. `UiButtonVisualState { Normal, Hover, Pressed,
  Disabled }`; `UI_BUTTON_TRANSITION_SCHEMA`. Валидация same-owner UiElement.
- Target priority: Disabled (authored/inherited `enabled=false` или
  CanvasGroup `interactable=false`) > Pressed (pointer held или keyboard
  press) > Hovered (topmost enabled pointer hit или keyboard/gamepad focus+
  navigation) > Normal. Chosen цвет заменяет snapshot `descriptor.color`
  (same-owner text/image не тонируются — Unity targetGraphic model);
  CanvasGroup alpha умножается ровно один раз. Authored scene не меняется.
- Fade: линейный от текущего blended цвета; mid-fade retarget стартует с
  current; `fade_duration=0` мгновенно. `update_hover(scene,dt)` двигает
  transition; public `advance_transitions(dt)->bool`; pointer press/release/
  move, key press/release/cancel, traverse, focus_owner, cancel
  пересчитывают состояние. Getters: `button_color(owner)`,
  `button_visual_state(owner)`, `has_button_transitions()`,
  `snapshot_matches_layout(&admitted)`.
- Checkpoint: optional per-element `button` block (`state/current/from/to/
  elapsed`), legacy JSON без поля и без style; strict validation, restore
  отклоняет несоответствия; в `SceneUiSnapshotCheckpoint` не входит.
- Host wiring: native — без изменений (ui_cache читает runtime snapshot
  динамически, tick вызывает update_hover); editor — `game_ui_input`
  merged `button_color` в runtime_frame, admission через
  `snapshot_matches_layout`, portable restore; web — `project_game/game_ui`
  advance_transitions(dt) per encode + blur clear hover. Web hover edge
  (pointer_move/leave) не подключён: затронутые файлы грязные от concurrent
  session; exact hunks перечислены в отчёте агента.
- 218 ui_ тестов (13 новых), editor game_ui_input 29 tests (+2), native ui 14,
  web wasm check. Ограничения: fill-only tint; normal_color заменяет
  authored UiElement.color; web hover требует optional hunks.

## Аудио: AudioSource spread

- `AudioSource.spread: f32` 0..=360, serde default 0; `AUDIO_SOURCE_SPREAD_MIN/
  MAX` экспортированы, `source_spread(owner)` getter, `set_source_spread(...)`
  setter live.
- Stereo power-spread approximation: equal-power azimuth gain pair power-
  averaged по virtual azimuth ± spread/2 → closed form
  `p_eff = p * sinc(spread/2 rad)`, `L'=A*sqrt((1-p_eff)/2)`,
  `R'=A*sqrt((1+p_eff)/2)`. `spread=0` — bit-exact legacy; 360 — равные
  уровни A/√2 при том же total power; ширина монотонно растёт.
  Применяется к full-3D gains до cone/occlusion, elevation ILD,
  spatial_blend, pan_stereo; ITD/head-shadow/pinna/low-pass остаются от
  фактического azimuth. 2D sources (spatial=false или spatial_blend Some(0))
  игнорируют spread; partial blend применяет только к 3D term.
- Sync/setter без restart; checkpoint descriptor roundtrip; legacy wire
  missing spread →0 and bit-exact. 200 аудио-тестов gameplay (+5), voxy_audio
  109. Summary `game.audio-source.v1` дополнен.
- Ограничения: stereo-only approximation без multichannel/decorrelation/
  per-direction HRTF/ITD; centred equal-power source уже equal-level, поэтому
  spread не даёт слышимой ширины; spread-derived channel gains не
  валидируются при checkpoint restore (как pan_stereo).

## Проверка

- `cargo test -p voxy_gameplay --lib` — 1288 passed, 0 failed.
- `cargo test -p voxy_navigation --lib` — 43 passed.
- `cargo test -p voxy_editor --lib mcp::schemas::tests` — 7 passed (109 схем).
- editor game_ui_input 29 passed; web wasm check OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7319 passed, 0 failed,
  432 ignored**. Button runtime вынесен в
  `ui_runtime/button_transitions.rs` для line budget.
