# Unity parity, раунд 52: 2D trigger host wiring (editor/native/web) и checkpoint

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-51-2026-12-19.md](unity-parity-round-51-2026-12-19.md).
MCP-каталог остаётся **126** (новых authored-схем нет).

## Host wiring

- **Editor**: `PlaySession.triggers_2d: Option<Scene2dTriggerTracker>` (cleared в
  stop); в `advance_game_frame` lazily built с `MAX_TRIGGER_PAIRS_2D`, `update(scene)`
  once per accepted fixed step после `SceneDynamics::step`; события идут через
  прежнюю 3D dispatch-цепочку (`portable.events` → SceneSwitch::trigger →
  behaviors.trigger_event → decal path); reset в scene_transition; init в
  portable_scene_setup; restore в portable_play/restore.
- **Native**: `StandaloneRuntime.triggers_2d`, built в `build_for_loaded`,
  sampled после 3D tracker и chained в тот же `trigger_events`/SceneSwitch/
  behavior/decal loop.
- **Web**: `Dynamics.triggers_2d` в `project_game/simulation.rs`, built, updated
  после `SceneDynamics::step`, chained в SceneSwitch/behavior loop.
- **Порядок** (defined & tested): 3D tracker sequence first (swept-crossing
  order preserved), затем 2D: exits before enters, each phase sorted
  `(trigger, collider)` node identity. Каждое событие dispatched once. Без 2D
  контента 3D trigger тесты неизменны (2D tracker пуст).
- Edge note: node owning both BoxTrigger и BoxTrigger2D + overlapping collider
  с 3D и 2D shapes → два независимых одинаковых TriggerEvent (trackers separate;
  domain tag отсутствует; dedupe не добавлен).

## Checkpoints

- Editor `PlaySessionCheckpoint.triggers_2d: Option<Scene2dTriggerCheckpoint>`
  (`default` + skip None), captured only non-empty; envelope rejects for
  scene-less/idle, pair cap; restore: running session всегда builds tracker via
  from_checkpoint (legacy missing → empty pairs → current overlaps enter on next
  update); idle remains None. Retired handles awaiting Exit restore. No version
  bump.
- Native: optional field в `save::Slot` (`voxy_player/desktop/save.rs`), pair-cap
  validation, capture omits empty, restore via SceneCheckpointView.
- Portable editor: capture non-empty pairs (`portable_play/capture.rs`),
  install_portable restore, portable_scene_setup init.
- Tamper validation: unknown identity, self pair, duplicate, wrong version,
  over-capacity, idle-with-2D-triggers rejected; candidate dropped before
  publication.
- Legacy bytes compatible: поля omitted when empty.
- Tests new: editor 4 (falling body Enter/Exit; 3D before 2D ordering;
  checkpoint rebind no duplicate Enter/Exit/re-Enter/legacy/tamper/empty skip;
  portable continuation bit-identical); native 1 (tick + checkpoint restore/
  tamper/legacy/byte-equal continuation). editor 885, native 163; player 8;
  physics_2d 21.
- Files: editor play_mode/play_session/checkpoint/portable_play/scene_transition/
  resource_checkpoint/restore_barrier/lib/game_host_tests; native runtime+
  checkpoint; voxy_player desktop/save; web simulation; gameplay triggers.rs
  doc-only. New public: StandaloneRuntime::triggers_2d, Slot::triggers_2d only.
- Ограничения: web has no host-side test harness (wasm compile only; no web
  checkpoint; 3D triggers behavior-only too); no cross-domain dedupe for same
  node carrying both trigger kinds; wasm clippy blocked pre-existing lints.

## Проверка

- Temp: editor 885, native 163, player 8, gameplay physics_2d::triggers 21;
  fmt/clippy/wasm/depgraph OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8359 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
