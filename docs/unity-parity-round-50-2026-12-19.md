# Unity parity, раунд 50: 2D box triggers и Scene2dTriggerTracker

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-49-2026-12-19.md](unity-parity-round-49-2026-12-19.md).
MCP-каталог 124 → **125** схем (`game.box-trigger-2d.v1`).

## BoxTrigger2D

- Новый serde-компонент `BoxTrigger2D` (`game.box-trigger-2d.v1`,
  deny_unknown_fields): `half_extents: [f32;2]` finite >0, `enabled: bool`
  default true; `valid()`. Root node translation (x,y) центр, X/Y scale ×
  half_extents, Z rotation CCW radians; planar-rotation/finite/positive-scale
  checks даже для inactive/disabled. Trigger не может делить node с
  RigidBody2D/StaticBody2D (rejected). Валидация `validate_box_triggers_2d`
  (lib register/validate; inactive/disabled validated).
- Overlap: existing exact 4-axis `physics::oriented_2d::sat_gap_2d <= 0.0`;
  touching counts; pose-sampled (not swept). Colliders — active `RigidBody2D`
  only; `StaticBody2D` excluded (tested).
- Exports: `BoxTrigger2D`, `Scene2dTriggerTracker`, `Scene2dTriggerCheckpoint`,
  `MAX_TRIGGER_PAIRS_2D=65_536`, `MAX_TRIGGERS_2D=4_096`,
  `validate_box_triggers_2d`.

## Scene2dTriggerTracker

- API: `new(scene, max_pairs)`, `update(scene) -> Result<Vec<TriggerEvent>,
  GameplayError>`, `pairs()/len/is_empty/contains/max_pairs/clear`,
  `checkpoint(&SceneCheckpointView) -> Scene2dTriggerCheckpoint`,
  `restore(scene_view, Option<&checkpoint>)`, `from_checkpoint(...)`.
  Reuse `voxy_scene::{TriggerEvent, TriggerPhase}` (trigger=trigger node,
  collider=body owner).
- Events: exits first, затем enters, каждый sorted by (trigger,collider);
  persistent overlaps ничего не эмитят. Disabled/inactive/removed trigger
  и inactive/removed body → Exit на следующем update со старыми handles.
  Ошибки validation/foreign scene/pair capacity оставляют pair set unchanged.
- Checkpoint `Scene2dTriggerCheckpoint { version: 1, pairs: Vec<[ObjectId;2]> }`
  preserves retired identities reserved by view for pending Exit; tampered
  version/pair count/unknown ids/self/duplicate pairs reject atomic; `None` =
  legacy absent state → clears pairs и текущие overlaps report Enter on next
  update.
- Tests: 21 new (serde/validation/inactive; enter/stay no duplicate/exit;
  trigger move/rotation/scale; body move/rotate/remove/disable; multiple
  triggers/bodies; max pairs; deterministic; remove trigger; checkpoint
  restore/legacy/tamper; no body/trigger; oriented overlap; legacy 2D/query
  unaffected) + public API integration test. gameplay 1977, physics_2d 64,
  integration 51, editor 879 temp.
- Ограничения: **no host tick integration** (API-only: hosts call `update` после
  `Scene2dPhysics::step` и используют existing trigger dispatch); pose-sampled
  (no swept CCD); only root dynamic RigidBody2D colliders; static bodies
  excluded; no trigger layers/filter masks; no behaviors integration.

## Проверка

- Temp: gameplay 1977, physics_2d 64, integration 51, editor 879; fmt/clippy/
  wasm/depgraph OK.
- Финальный чистый worktree на итоговом коммите: `cargo fmt --all -- --check`,
  `cargo clippy --locked --workspace --all-targets -- -D warnings`, depgraph
  source-budget и `tools/check_engine_boundaries.py` — OK; `cargo test --locked
  --workspace --lib --bins --tests --no-fail-fast` — **8339 passed, 0 failed,
  433 ignored**; `cargo check -p voxy_web --target wasm32-unknown-unknown
  --lib --tests` — OK.
