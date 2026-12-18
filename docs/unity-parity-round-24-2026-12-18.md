# Unity parity, раунд 24: web UI wheel/drag-scroll/tooltip wiring, VideoPlayer step/seek/time_update_mode

Дата: 18 декабря 2026 года. Продолжение
[unity-parity-round-23-2026-12-18.md](unity-parity-round-23-2026-12-18.md).
MCP-каталог остаётся **113** (новых authored-схем нет).

## Web: wheel, drag-scroll, scrollbar, hover/tooltip timer

- Wheel: document-level non-passive listener в `web/game.html` (переживает
  canvas replacement); preventDefault только когда scroll-контейнер потребил
  wheel; ctrl/meta (browser zoom) и non-canvas — default. Export
  `project_game_pointer_wheel(client_x,client_y,delta_x,delta_y,delta_mode)` →
  `Interface::wheel` → refresh + `UiRuntime::scroll_at`; `pointer_input::
  wheel_scroll_delta` нормализует deltaMode 0/1/2 в backing-store px по той же
  CSS→canvas шкале (pixel=CSS px, line=40 CSS px, page=90% canvas extent), знак
  сохраняется, non-finite rejected, clamp ±4096. Wheel отменяет inertia.
- Drag-scroll: `Interface::pointer_move` при held press вызывает `drag_scroll`
  (и `drag_scrollbar` для thumb drag), как native; plain hover — cheap router.
  `pointer_down` начинает scrollbar thumb/track; `pointer_up` завершает; web HUD
  рисует scrollbar tracks/thumbs (scrollbar_rects). Существующий
  `advance_scroll_inertia(dt)` получает live dt от drag motion; release
  запускает coast.
- Hover/tooltip: `Display::update` одним clamped browser-clock dt (0..0.25 s)
  для inertia → refresh → `update_hover(graph, dt)` → snapshot; tooltips
  (UiTooltipView::prepare) рисуются overlay plate + text passes после HUD
  labels; cache key включает tooltip; задержка/скрытие на leave работают.
  Button transitions больше не тикаются дважды (update_hover сам
  advance_transitions).
- Критично: web `project_registry` не регистрировал UiScroll, UiTooltip,
  UiControl, UiTextInput, UiDropdown/Options, UiTabPage, UiLayoutGroup/Child —
  такие сцены падали unknown schema; добавлен `ui_codecs::register_input_codecs`
  в project_registry.
- Files: pointer_input.rs, browser/game.rs, game_ui.rs, project_game.rs, lib.rs,
  web/game.html, новые pointer_host.rs (перенос entrypoint'ов для line budget) и
  ui_codecs.rs. Web lib 49 (+4); wasm check/clippy OK; depgraph budgets OK.
  Chrome CDP E2E webgl+webgpu DPR1+DPR2: line wheel 40, pixel160, page629,
  drag90, inertia95→123 coast; wheel-cancel; scrollbar thumb/track; tooltip
  delay 1.25s (0 before, 8658px after, 0 leave); hover/touch/locale regressions
  PASS.
- Ограничения: 5-й аргумент delta_mode; line step40 CSS px, page90% canvas
  (native page mode нет); web по-прежнему не рисует control indicators/caret
  overlay (pre-existing); scrollbar drawing добавлен.

## VideoPlayer: step_frames, seek_relative, time_update_mode, getters

- `VideoTimeUpdateMode { GameTime (default, "game_time"), UnscaledGameTime
  ("unscaled_game_time") }`; `VideoPlayerElement.time_update_mode`
  serde-default skip default → legacy descriptor JSON byte-identical;
  `VideoPlayerState.time_update_mode`, `SceneVideoRuntime::time_update_mode(owner)`.
  Metadata-only (в fixed-step движке нет timescale — both advance identically;
  не checkpointed; restore from descriptor). unknown strings reject.
- `SceneVideoRuntime::{step_frames(scene, owner, frames: i32), seek_relative(scene,
  owner, seconds: f64), clock_time(owner), is_looping(owner), time_update_mode(owner)}`
  (+ существующие elapsed/frame_count/duration_seconds/playback_speed/status).
  `step_frames` принимает positive/negative/zero frames в любом статусе
  (статус preserved), дробная elapsed phase сохраняется (`time` moves by
  frames/fps); looping — modulo (whole cycles = wrap count; backward wrap
  emits Looped), non-looping — clamp к first/last; events per call: FrameReady
  если frame changed, затем Looped (wrap любое направление) и/или Completed
  (non-looping forward step past end, informational, status не меняется);
  zero silent; untracked → Ok(false); i64 math. `seek_relative` = signed offset
  от current time, clamp [0,duration] (negative → frame0), preserves status,
  thin wrapper over seek_time (Seeked event semantics), nonfinite rejected.
  `clock_time` alias of `time`; `play` из naturally completed non-looping clips
  по-прежнему restarts from start_frame (existing test).
- New controls moved в `ui_runtime/video/controls.rs` (video.rs production 1439,
  controls 248) чтобы удержать line budget. Literals обновлены в
  mcp/schemas/ui.rs, editor play_session/checkpoint.rs, native runtime/checkpoint.rs;
  schema summary обновлён.
- 9 новых video тестов (48 total) + gameplay 1566 temp; editor video 2,
  native slot roundtrip 1; clippy/fmt/depgraph pass.
- Ограничения: no VideoRenderMode/wait_for_first_frame/audio/subtitle/codec/URL,
  no set_playing_speed alias; time_update_mode metadata only; `Completed` в
  step_frames — только event (status never changed); backward clamp не emits
  Completed; seek_relative negative clamps to 0.

## Проверка

- Temp: gameplay 1566, web 49.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **7716 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK. New video controls moved into
  `ui_runtime/video/controls.rs` под line budget.
